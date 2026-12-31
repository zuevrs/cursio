//! Where things live, what the user may change, and what is remembered
//! between runs.
//!
//! * `config.toml` is the user's: Cursio only reads it.
//! * `state.json` is Cursio's: the layout of the window and the choices made
//!   with the keyboard (light or dark, zoom).
//! * the socket and the log of the session server live beside the state.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// How many folders may be named to look for projects in.
const MOST_ROOTS: usize = 16;
const MOST_ACP: usize = 64;
/// The most days that `worktree_clean_days` and `worktree_idle_days` wait, and what the switch of Settings asks for when it is turned on (a week).
pub const MOST_CLEAN_DAYS: u32 = 365;
pub const CLEAN_DAYS_ON: u32 = 7;
/// The most that `worktree_max_count` (Worktrees of Tasks for each Project) and `worktree_max_gb` (the room they take together, in gigabytes) are held to: a typing
/// mistake is a number that a disk can hold, not a cap that is never met.
pub const MOST_WORKTREE_COUNT: u32 = 1_000;
pub const MOST_WORKTREE_GB: u32 = 100_000;
/// How long the programs of a closed tab stay alive when the file says nothing (`closed_tab_keep_secs`): ten minutes. The most it is held to is a day: a typing mistake is a number of
/// seconds that a person can wait for, not a program that is kept for a lifetime.
pub const CLOSED_TAB_KEEP_SECS: u32 = 600;
pub const MOST_CLOSED_TAB_KEEP_SECS: u32 = 86_400;
/// How many models may be starred for one agent, and how long the value of a model may be (a hand-made file is held to what a list can hold).
pub const MOST_STARS: usize = 64;
const MOST_MODEL_CHARS: usize = 200;
/// The word of the `editor` key that leaves the choice of the editor to Cursio (`editor::auto` in the window). The key left out says the same, and
/// the settings never write this word: Auto is the key taken out (`config_edit`, `Pick::Editor`). It lives here because `editor.rs` is the window's.
pub const EDITOR_AUTO: &str = "auto";

/// Whether a value that names a model (a star, the model for small jobs) can be one: not empty, short, one line.
fn usable_model_value(value: &str) -> bool {
    !value.is_empty() && value.chars().count() <= MOST_MODEL_CHARS && !value.contains(char::is_control)
}

/// How long the line of a program and its flags may be (`[agent_program]`).
const MOST_PROGRAM_CHARS: usize = 400;

/// Whether a line can be the program of an agent and its flags: not empty, short, one line. Whether it is a program and words is for `catalogue::program_words`, which the page says.
fn usable_program_line(line: &str) -> bool {
    !line.is_empty() && line.chars().count() <= MOST_PROGRAM_CHARS && !line.contains(char::is_control)
}

/// How long the command that runs when a Worktree is made or removed may be (`worktree_made_command`, `worktree_removed_command`): what a project's own setup may be.
const MOST_HOOK_BYTES: usize = 4096;

/// Whether a text can be the command of a Worktree that is made or removed: not empty, not longer than a project's setup may be, and with no NUL, which no shell
/// is given. What it does is the person's own.
fn usable_hook_command(command: &str) -> bool {
    !command.is_empty() && command.len() <= MOST_HOOK_BYTES && !command.contains('\0')
}

/// The stars of a file as the window works with them: each value trimmed and kept once, in the order it was starred, those that cannot be a model's
/// left out, at most `MOST_STARS` for an agent (the first ones), and an agent that is left with none has no key.
fn tidy_stars(stars: std::collections::BTreeMap<String, Vec<String>>) -> std::collections::BTreeMap<String, Vec<String>> {
    stars
        .into_iter()
        .filter(|(agent, _)| !agent.trim().is_empty())
        .filter_map(|(agent, values)| {
            let mut kept: Vec<String> = Vec::new();
            for value in values {
                let value = value.trim().to_string();
                if usable_model_value(&value) && !kept.contains(&value) && kept.len() < MOST_STARS {
                    kept.push(value);
                }
            }
            (!kept.is_empty()).then_some((agent, kept))
        })
        .collect()
}

// ---- paths ---------------------------------------------------------------

/// `var` (the `HOME` of the environment) when it is set and not empty, else the home that the password file gives this user, else a
/// folder that nobody can write in. It was `/tmp` once, which is anyone's: a program that is started with no `HOME` (cron, a harness
/// that clears the environment) then read its configuration, which names the programs that Cursio starts, from `/tmp/.config/cursio`
/// and kept its socket and its state in `/tmp`, places that another account can fill. An empty `HOME` was the folder that the program
/// ran in, which for an agent's tool is a cloned project.
pub fn home_of(var: Option<std::ffi::OsString>) -> PathBuf {
    var.filter(|home| !home.is_empty()).map(PathBuf::from).or_else(passwd_home).unwrap_or_else(unwritable_home)
}

/// The folder that is taken for a home when the system names none: one that no ordinary account can write in.
#[cfg(unix)]
fn unwritable_home() -> PathBuf {
    PathBuf::from("/var/empty")
}

/// The same on Windows: the profile that new accounts are copied from, which only an administrator may change.
#[cfg(windows)]
fn unwritable_home() -> PathBuf {
    PathBuf::from("C:\\Users\\Default")
}

/// The home of this account where the system keeps one for it, which on Windows is the drive and the path that the logon set: the
/// place that `USERPROFILE` names is asked first and this is for a program that was started with an environment that left it out.
#[cfg(windows)]
fn passwd_home() -> Option<PathBuf> {
    let (drive, path) = (std::env::var_os("HOMEDRIVE")?, std::env::var_os("HOMEPATH")?);
    let mut home = drive;
    home.push(path);
    (!home.is_empty()).then(|| PathBuf::from(home))
}

/// The home of this user in the password file, when it has one. `getpwuid_r` with a buffer of its own: `getpwuid` answers from one
/// buffer that every thread shares on Linux, and this is asked from any thread.
#[cfg(unix)]
fn passwd_home() -> Option<PathBuf> {
    // SAFETY: `passwd` is a C struct of integers and pointers, for which all zero bytes is a valid value; `getpwuid_r` fills it with text
    // that lives in `buf`, which outlives the use of the name below, and says through `found` whether there was an entry.
    unsafe {
        let mut entry: libc::passwd = std::mem::zeroed();
        let mut found: *mut libc::passwd = std::ptr::null_mut();
        let mut buf = [0 as libc::c_char; 4096];
        let said = libc::getpwuid_r(libc::getuid(), &mut entry, buf.as_mut_ptr(), buf.len(), &mut found);
        if said != 0 || found.is_null() || entry.pw_dir.is_null() {
            return None;
        }
        let dir = std::ffi::CStr::from_ptr(entry.pw_dir).to_str().ok()?;
        (!dir.is_empty()).then(|| PathBuf::from(dir))
    }
}

/// Where the session server keeps its socket, and where the layout is saved.
/// `CURSIO_HOME` moves it, which is how tests stay away from real sessions.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CURSIO_HOME") {
        return PathBuf::from(dir);
    }
    #[cfg(any(test, test_support))]
    {
        // The folder of a test process is named by its process id and nothing removes it, so a process that is given the id of an earlier
        // one (ids come round) would read what that one saved: the marks of the Sessions panel, for one. The first use in a process empties
        // it, so that what lies in it is this process's own, and no later use does, or what one test saved would be gone before the next. It is
        // taken away when the process ends.
        static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        HOME.get_or_init(|| {
            let home = std::env::temp_dir().join(format!("cursio-test-home-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&home);
            crate::testkit::scratch::remove_at_exit(&home);
            home
        })
        .clone()
    }
    #[cfg(not(any(test, test_support)))]
    {
        crate::os_paths::data_dir()
    }
}

/// The name of the file of the marks of the Sessions panel (names, pins, groups, what was archived) in the state folder (`data_dir`).
pub const SESSION_MARKS_FILE: &str = "session-marks.json";

/// The marks of the Sessions panel that an earlier window test left are gone: the state folder of a test process is one for all of its tests (`data_dir`), and a group that one made is a head
/// in the list of every window that is drawn after it. `probe::lock_window` does it as the window lock is taken, so each window test begins with none. A folder that `CURSIO_HOME` names is a
/// person's choice and is not emptied.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub fn forget_test_marks() {
    if std::env::var_os("CURSIO_HOME").is_none() {
        let _ = std::fs::remove_file(data_dir().join(SESSION_MARKS_FILE));
    }
}

#[cfg(unix)]
pub fn socket_path() -> PathBuf {
    crate::os_paths::runtime_dir().join("cursio.sock")
}

/// Windows: the name of the socket is the file that holds the port and the key of the server (`os_socket`), and this is its name.
#[cfg(windows)]
pub fn socket_path() -> PathBuf {
    data_dir().join("server.json")
}

/// Why a socket cannot be at `path`, in one plain line, or nothing when it can (b231). The system cuts the path of a unix socket at the
/// room of `sun_path` (104 bytes on a Mac, 108 on Linux, one of them for the end of the path) and says "path must be shorter than SUN_LEN"
/// of one that does not fit, which says neither whose folder is too deep nor what to do about it.
#[cfg(unix)]
pub fn socket_path_problem(path: &std::path::Path) -> Option<String> {
    use std::os::unix::ffi::OsStrExt as _;
    let room = std::mem::size_of::<libc::sockaddr_un>() - std::mem::offset_of!(libc::sockaddr_un, sun_path);
    let bytes = path.as_os_str().as_bytes().len();
    (bytes >= room).then(|| {
        format!(
            "the socket path {} is too long: {bytes} bytes, and this system takes at most {}; put CURSIO_HOME at a shorter folder",
            path.display(),
            room - 1,
        )
    })
}

/// Windows: the name of a socket is the name of a file there, and the length of a file's name is the system's to refuse in its own words and not
/// an address's to run out of.
#[cfg(windows)]
pub fn socket_path_problem(_path: &std::path::Path) -> Option<String> {
    None
}

pub fn state_path() -> PathBuf {
    data_dir().join("state.json")
}

/// Where the layout of a machine is kept: this Mac in `state.json`, any other
/// in a file of its own, named after it.
pub fn state_path_for(machine: Option<&str>) -> PathBuf {
    match machine {
        None => state_path(),
        Some(name) => {
            // A name of a computer is the person's own text (an ssh `Host` can be as long as they like) and a file's name is at most 255
            // bytes: `state-`, the letters, `-`, eight of the hash and `.json` leave 235 for them. A longer name that was cut is told
            // from another by the hash of the whole.
            let safe: String = name
                .chars()
                .map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch } else { '_' })
                .take(235)
                .collect();
            // Two names that differ only in the characters replaced must not
            // share a file.
            let mut hash: u32 = 2166136261;
            for byte in name.bytes() {
                hash = (hash ^ u32::from(byte)).wrapping_mul(16777619);
            }
            data_dir().join(format!("state-{safe}-{hash:08x}.json"))
        }
    }
}

/// A computer is called by another name (Settings, Computers, Rename): the layout it kept is the file that is named after it (`state_path_for`), so it is moved to the file the new name
/// has, and the window that opens the computer again finds its tabs as they were. True when there was a layout to move; a layout that the new name already had (of a computer that was
/// called that once) is the one that is written over, as the computer that is renamed is the one the person means. An error is the system's, in its words.
pub fn rename_state_file(from: &str, to: &str) -> std::io::Result<bool> {
    let (old, new) = (state_path_for(Some(from)), state_path_for(Some(to)));
    if old == new || !old.exists() {
        return Ok(false);
    }
    crate::os_fs::rename_over(&old, &new)?;
    Ok(true)
}

/// Where the logs and the crash files are: `logs` in the data folder on Windows (`%LOCALAPPDATA%\cursio\logs`, so that a person who is asked for
/// a log opens one folder), and the data folder itself where they have always been (a Mac keeps `window.log` and `server.log` beside
/// `state.json`).
pub fn logs_dir() -> PathBuf {
    logs_dir_in(&data_dir(), cfg!(windows))
}

/// `logs_dir` for a data folder, and for Windows or not, that are given.
pub fn logs_dir_in(data: &std::path::Path, windows: bool) -> PathBuf {
    if windows { data.join("logs") } else { data.to_path_buf() }
}

pub fn log_path() -> PathBuf {
    logs_dir().join("server.log")
}

pub fn config_path() -> PathBuf {
    if let Some(path) = std::env::var_os("CURSIO_CONFIG") {
        return PathBuf::from(path);
    }
    crate::os_paths::config_dir().join("cursio").join("config.toml")
}

/// The path of the settings file as one line of text, whole, as a person pastes it (`Copy settings path`, and the button of the About page): what
/// `config_path` says, with a letter that no text can hold written as the replacement character.
pub fn config_path_text() -> String {
    config_path().to_string_lossy().into_owned()
}

/// Where plugin folders (`<id>/plugin.toml`) live, beside `config.toml`.
pub fn plugins_dir() -> PathBuf {
    crate::plugin_host::plugins_dir_for(&config_path())
}

// ---- config --------------------------------------------------------------

/// The ids of the named looks of the window, in the order the picker lists them. The looks themselves are
/// `theme::schemes`, which only a build with a window has; the `theme` key is read against this list, so that a Cursio
/// with no window (the session server of another computer) reads the same file as one with. A test in the window's
/// build holds the two the same.
pub const SCHEME_IDS: [&str; 33] = [
    "dark", "light", "solarized-dark", "solarized-light", "gruvbox-dark", "gruvbox-light", "nord", "dracula", "tokyo-night",
    "catppuccin-mocha", "catppuccin-latte", "one-dark", "rose-pine", "everforest-dark", "kanagawa", "ayu-mirage",
    // build118 t2: nine more, at the end.
    "one-light", "rose-pine-dawn", "tokyo-night-day", "everforest-light", "kanagawa-lotus", "ayu-light", "monokai", "github-dark",
    "material",
    // b3359: eight of Cursio's own, at the end.
    "ember", "moss", "graphite", "amethyst", "rosewood", "lagoon", "wisteria", "pebble",
];

/// What the `theme` key says: the system's light or dark, Cursio's own light or dark, or the id of one of the named
/// schemes (`SCHEME_IDS`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeChoice {
    /// Follow the system.
    #[default]
    Auto,
    Light,
    Dark,
    /// One of the named schemes, by its id.
    Scheme(&'static str),
}

impl ThemeChoice {
    /// What a word of the file means. An id that is not one of the schemes is the default (the system's), and no
    /// error: a file written by a Cursio that has more schemes still opens in one that has fewer.
    pub fn from_word(word: &str) -> ThemeChoice {
        let word = word.trim().to_ascii_lowercase();
        match word.as_str() {
            "auto" => ThemeChoice::Auto,
            // The two first looks, and what they were called when they were the only two.
            "dark" | "cursio-dark" => ThemeChoice::Dark,
            "light" | "cursio-light" => ThemeChoice::Light,
            // A look that came from another terminal (`cursio import`) is by an id of its own kind: whether its file is
            // still there is for the window to find out, which falls back to the system's look when it is not.
            other => SCHEME_IDS
                .iter()
                .copied()
                .find(|id| *id == other)
                .or_else(|| crate::import::intern(other))
                .map_or(ThemeChoice::Auto, ThemeChoice::Scheme),
        }
    }

    /// How the file says it.
    pub fn word(self) -> &'static str {
        match self {
            ThemeChoice::Auto => "auto",
            ThemeChoice::Light => "light",
            ThemeChoice::Dark => "dark",
            ThemeChoice::Scheme(id) => id,
        }
    }
}

impl<'de> Deserialize<'de> for ThemeChoice {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(|word| ThemeChoice::from_word(&word))
    }
}

/// The two looks that `theme = "auto"` moves between as the system turns light and dark (`theme_light`, `theme_dark`). Each side is
/// read as `theme` is; `Auto` on a side means it is not said, and the window wears Cursio's own look for that side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThemePair {
    pub light: ThemeChoice,
    pub dark: ThemeChoice,
}

impl ThemePair {
    /// Whether the person said either side. No window asks any more (fix157 t2: plain `auto` follows the system too, in Cursio's own two
    /// looks, so a side that is not said is no reason to stand still); only the tests of the file's keys say what is and is not said.
    #[cfg(any(test, test_support))]
    pub fn is_set(self) -> bool {
        self.light != ThemeChoice::Auto || self.dark != ThemeChoice::Auto
    }
}

/// A word in the log about what the file says that was put right. The log is the window's (`host`): the server on another
/// computer has none, and keeps the words to itself.
macro_rules! note {
    ($($arg:tt)*) => {{
        $crate::host::warn(module_path!(), format_args!($($arg)*));
    }};
}

/// `theme_light` and `theme_dark`: read as `theme` is, and an id that names no scheme is Cursio's own look for that side, with a word in
/// the log (the file is still taken whole: the same file is read by a Cursio that has more schemes).
fn theme_side<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<ThemeChoice, D::Error> {
    let word = String::deserialize(deserializer)?;
    let side = ThemeChoice::from_word(&word);
    let said = word.trim();
    if side == ThemeChoice::Auto && !said.is_empty() && !said.eq_ignore_ascii_case("auto") {
        note!("theme_light and theme_dark: no scheme is called {said:?}, so Cursio's own look is worn for that side");
    }
    Ok(side)
}

/// How heavy the text of the panes is drawn: a word (light, regular, medium) or a number from 100 to 900 in steps of 10, as the weights of a
/// variable font are numbered. A family that has no face of the weight is drawn in the nearest one it has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontWeight {
    Light,
    #[default]
    Regular,
    Medium,
    /// A number that is none of the three words' own (300, 400 and 500 are always `Light`, `Regular` and `Medium`): 100 to 900, a multiple of 10.
    Custom(u16),
}

/// The least and the most that a weight may be, and the step it is held to (`font.weight` as a number).
pub const FONT_WEIGHTS: (u16, u16) = (100, 900);
const FONT_WEIGHT_STEP: f64 = 10.0;

impl FontWeight {
    /// The weight a word names, in any case, or a number written as text (`"350"`); what is not a weight is none.
    pub fn from_word(word: &str) -> Option<FontWeight> {
        match word.trim().to_ascii_lowercase().as_str() {
            "light" => Some(FontWeight::Light),
            "regular" | "normal" => Some(FontWeight::Regular),
            "medium" => Some(FontWeight::Medium),
            other => other.parse::<f64>().ok().and_then(FontWeight::from_number).map(|(weight, _)| weight),
        }
    }

    /// The weight a number names: held to 100 to 900 and to a step of 10, the three round ones being the words. The second answer is whether the
    /// number was moved (to the range, not to the step), for the line that says so. A number that is none (`nan`, `inf`) is none.
    pub fn from_number(number: f64) -> Option<(FontWeight, bool)> {
        if !number.is_finite() {
            return None;
        }
        let (least, most) = (f64::from(FONT_WEIGHTS.0), f64::from(FONT_WEIGHTS.1));
        let held = number.clamp(least, most);
        let stepped = (held / FONT_WEIGHT_STEP).round() * FONT_WEIGHT_STEP;
        let weight = match stepped as u16 {
            300 => FontWeight::Light,
            400 => FontWeight::Regular,
            500 => FontWeight::Medium,
            other => FontWeight::Custom(other),
        };
        Some((weight, held != number))
    }

    /// The weight as the number the text system is asked for: 300, 400 and 500 for the three words, as they always were.
    pub fn number(self) -> u16 {
        match self {
            FontWeight::Light => 300,
            FontWeight::Regular => 400,
            FontWeight::Medium => 500,
            FontWeight::Custom(number) => number,
        }
    }

    /// The weight `by` lighter on that scale, held to the least a weight may be (`font.thin`): the same weight where `by` is nothing.
    pub fn lighter(self, by: u16) -> FontWeight {
        if by == 0 {
            return self;
        }
        let number = self.number().saturating_sub(by).max(FONT_WEIGHTS.0);
        FontWeight::from_number(f64::from(number)).map_or(self, |(weight, _)| weight)
    }
}

impl<'de> Deserialize<'de> for FontWeight {
    /// A word, or a number (a whole one, a float, or one written as text) held to 100 to 900; anything else is `regular` with a note.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        let number = match &value {
            toml::Value::Integer(number) => Some(*number as f64),
            toml::Value::Float(number) => Some(*number),
            toml::Value::String(text) => text.trim().parse::<f64>().ok(),
            // A yes or no, a list and a table are the wrong kind of value: the file is told which key it is, and the rest of it is read (fix150).
            _ => {
                return Err(<D::Error as serde::de::Error>::custom(format!(
                    "font.weight is a word (light, regular or medium) or a number from {} to {}",
                    FONT_WEIGHTS.0, FONT_WEIGHTS.1
                )));
            }
        };
        let read = match (&value, number) {
            (toml::Value::String(word), None) => FontWeight::from_word(word).map(|weight| (weight, false)),
            (_, Some(number)) => FontWeight::from_number(number),
            _ => None,
        };
        Ok(match read {
            Some((weight, held)) => {
                if held {
                    note!("config: font.weight {value} is outside {} to {}; {} is used", FONT_WEIGHTS.0, FONT_WEIGHTS.1, weight.number());
                }
                weight
            }
            None => {
                note!("config: font.weight {value} is not light, regular, medium or a number from {} to {}; regular is used", FONT_WEIGHTS.0, FONT_WEIGHTS.1);
                FontWeight::Regular
            }
        })
    }
}

pub use crate::font_cells::{BoldItalic, CELL_WIDTH_PERCENT, CellWidth, StrokeWeight, Thicken, Thin};
pub use crate::resize_look::ResizeRewrap;

impl<'de> Deserialize<'de> for CellWidth {
    /// A width that is none (a word that is not one, a list, a ratio such as `1.1`) is the font's own with a note, and one that is outside
    /// its range is held in it at `FontConfig::settle`: a width is not a reason to refuse the whole file.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        let read = match &value {
            toml::Value::Integer(number) => CellWidth::parse(&number.to_string()),
            toml::Value::Float(number) => CellWidth::parse(&number.to_string()),
            toml::Value::String(word) => CellWidth::parse(word),
            _ => None,
        };
        Ok(read.unwrap_or_else(|| {
            note!("config: font.cell_width {value} is not a share (\"110%\") or points (\"+1pt\"); 100% is used");
            CellWidth::default()
        }))
    }
}

impl<'de> Deserialize<'de> for Thicken {
    /// A word that is no setting, or a value that is no word, is `off` with a note. `true` and `false` are read, as Ghostty's file says them.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        let read = match &value {
            toml::Value::String(word) => Thicken::from_word(word),
            toml::Value::Boolean(on) => Some(if *on { Thicken::Light } else { Thicken::Off }),
            _ => None,
        };
        Ok(read.unwrap_or_else(|| {
            note!("config: font.thicken {value} is not off, light or strong; off is used");
            Thicken::Off
        }))
    }
}

impl<'de> Deserialize<'de> for Thin {
    /// A word that is no setting, or a value that is no word, is `off` with a note. `true` and `false` are read, as they are for `thicken`.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        let read = match &value {
            toml::Value::String(word) => Thin::from_word(word),
            toml::Value::Boolean(on) => Some(if *on { Thin::Light } else { Thin::Off }),
            _ => None,
        };
        Ok(read.unwrap_or_else(|| {
            note!("config: font.thin {value} is not off, light or strong; off is used");
            Thin::Off
        }))
    }
}

impl<'de> Deserialize<'de> for StrokeWeight {
    /// A word of the three and no other: a value that is none is an error that names the key, so that the file is read without it (the loader takes the one key out and says so) and the
    /// older `weight`, `thicken` and `thin` stand as they were.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        let read = match &value {
            toml::Value::String(word) => StrokeWeight::from_word(word),
            _ => None,
        };
        read.ok_or_else(|| <D::Error as serde::de::Error>::custom("font.stroke_weight is thinner, normal or thicker"))
    }
}

impl<'de> Deserialize<'de> for BoldItalic {
    /// A word that is no setting, or a value that is no word, is `both` with a note: a face is not a reason to refuse the whole file. `true` and `false` are read as the switch they were.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        let read = match &value {
            toml::Value::String(word) => BoldItalic::from_word(word),
            toml::Value::Boolean(on) => Some(if *on { BoldItalic::Both } else { BoldItalic::Neither }),
            _ => None,
        };
        Ok(read.unwrap_or_else(|| {
            note!("config: font.bold_italic {value} is not both, drawn, bold, italic or neither; both is used");
            BoldItalic::Both
        }))
    }
}

impl<'de> Deserialize<'de> for ResizeRewrap {
    /// A word that is no setting, or a value that is no word, is `cross-fade` with a note: the way a pane is redrawn while it is dragged is not a reason to
    /// refuse the whole file. `true` and `false` are read as the switch they were.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        let read = match &value {
            toml::Value::String(word) => ResizeRewrap::from_word(word),
            toml::Value::Boolean(on) => Some(if *on { ResizeRewrap::CrossFade } else { ResizeRewrap::Off }),
            _ => None,
        };
        Ok(read.unwrap_or_else(|| {
            note!("config: terminal.resize_rewrap {value} is not off or cross-fade; cross-fade is used");
            ResizeRewrap::CrossFade
        }))
    }
}

/// The shape of a pane's cursor, as `[terminal] cursor_shape` says it. `auto` is what the program asks for (a shell at its prompt may ask for
/// a bar and an editor for a block: DECSCUSR), exactly as the panes have always drawn it; any other word is a shape that stays, whatever the
/// program asks. A program that hides the cursor still hides it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorShapeSetting {
    #[default]
    Auto,
    Block,
    /// A block whose corners are soft.
    Rounded,
    Bar,
    Underline,
}

impl CursorShapeSetting {
    /// The shape a word names, in any case; what is not a shape is none.
    pub fn from_word(word: &str) -> Option<CursorShapeSetting> {
        match word.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(CursorShapeSetting::Auto),
            "block" => Some(CursorShapeSetting::Block),
            "rounded" => Some(CursorShapeSetting::Rounded),
            "bar" => Some(CursorShapeSetting::Bar),
            "underline" => Some(CursorShapeSetting::Underline),
            _ => None,
        }
    }

    /// How the file says it.
    pub fn word(self) -> &'static str {
        match self {
            CursorShapeSetting::Auto => "auto",
            CursorShapeSetting::Block => "block",
            CursorShapeSetting::Rounded => "rounded",
            CursorShapeSetting::Bar => "bar",
            CursorShapeSetting::Underline => "underline",
        }
    }
}

impl<'de> Deserialize<'de> for CursorShapeSetting {
    /// A word that is no shape, or a value that is no word, is `auto` with a note: a cursor is not a reason to refuse the whole file.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        Ok(value.as_str().and_then(CursorShapeSetting::from_word).unwrap_or_else(|| {
            note!("config: terminal.cursor_shape {value} is not auto, block, rounded, bar or underline; auto is used");
            CursorShapeSetting::Auto
        }))
    }
}

/// The look of a cursor's trail while `[terminal] cursor_trail` is on, as `cursor_trail_style` says it. `cells` is the trail as it always was (the cells the cursor crossed, lit and fading together);
/// the nine others are named looks, drawn as shapes between the cell the cursor left and the one it came to (`cursor_kit/effect.rs`): a smear, a wipe, a comet, a flame with and without its tail, a flare
/// round the new cell, a band of colours, a ramp, and the old cell left standing for a moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrailStyle {
    #[default]
    Cells,
    Warp,
    Sweep,
    Comet,
    Blaze,
    BlazeTapered,
    BlazeNoTrail,
    Rainbow,
    Gradient,
    Frozen,
}

impl TrailStyle {
    /// Every look, in the order the setting lists them.
    pub const ALL: [TrailStyle; 10] = [
        TrailStyle::Cells,
        TrailStyle::Warp,
        TrailStyle::Sweep,
        TrailStyle::Comet,
        TrailStyle::Blaze,
        TrailStyle::BlazeTapered,
        TrailStyle::BlazeNoTrail,
        TrailStyle::Rainbow,
        TrailStyle::Gradient,
        TrailStyle::Frozen,
    ];

    /// The look a word names, in any case and with or without its dashes (`blaze-tapered`, `blaze tapered` and `BlazeTapered` are one word); what is not a look is none.
    pub fn from_word(word: &str) -> Option<TrailStyle> {
        let plain: String = word.chars().filter(|ch| !(ch.is_whitespace() || matches!(ch, '-' | '_'))).flat_map(char::to_lowercase).collect();
        TrailStyle::ALL.into_iter().find(|style| style.word().replace('-', "") == plain)
    }

    /// How the file says it.
    pub fn word(self) -> &'static str {
        match self {
            TrailStyle::Cells => "cells",
            TrailStyle::Warp => "warp",
            TrailStyle::Sweep => "sweep",
            TrailStyle::Comet => "comet",
            TrailStyle::Blaze => "blaze",
            TrailStyle::BlazeTapered => "blaze-tapered",
            TrailStyle::BlazeNoTrail => "blaze-no-trail",
            TrailStyle::Rainbow => "rainbow",
            TrailStyle::Gradient => "gradient",
            TrailStyle::Frozen => "frozen",
        }
    }
}

impl<'de> Deserialize<'de> for TrailStyle {
    /// A word that is no look, or a value that is no word, is `cells` with a note: a trail is not a reason to refuse the whole file.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        Ok(value.as_str().and_then(TrailStyle::from_word).unwrap_or_else(|| {
            note!("config: terminal.cursor_trail_style {value} is not cells, warp, sweep, comet, blaze, blaze-tapered, blaze-no-trail, rainbow, gradient or frozen; cells is used");
            TrailStyle::Cells
        }))
    }
}

/// Where the text of a pane stands when the pane is not a whole number of rows tall, as `[terminal] grid_anchor` says it (b3505, experimental; Rex Beta pins the terminal's grid to the top or
/// the bottom of the pane). `top` is what the panes have always done: the spare height is under the last row. `bottom` puts it above the first row, so that the last row keeps its place
/// against the foot of the pane, and the prompt does not move while the pane is made taller or shorter by less than a row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GridAnchor {
    #[default]
    Top,
    Bottom,
}

impl GridAnchor {
    /// The anchor a word names, in any case; what is not an anchor is none.
    pub fn from_word(word: &str) -> Option<GridAnchor> {
        match word.trim().to_ascii_lowercase().as_str() {
            "top" => Some(GridAnchor::Top),
            "bottom" => Some(GridAnchor::Bottom),
            _ => None,
        }
    }

    /// How the file says it; only the tests ask, so it is built for them alone.
    #[cfg(any(test, test_support))]
    pub fn word(self) -> &'static str {
        match self {
            GridAnchor::Top => "top",
            GridAnchor::Bottom => "bottom",
        }
    }
}

impl<'de> Deserialize<'de> for GridAnchor {
    /// A word that is no anchor, or a value that is no word, is `top` with a note: where the text stands is not a reason to refuse the whole file.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        Ok(value.as_str().and_then(GridAnchor::from_word).unwrap_or_else(|| {
            note!("config: terminal.grid_anchor {value} is not top or bottom; top is used");
            GridAnchor::Top
        }))
    }
}

/// When the bar over a pane's history is drawn, as `[terminal] scrollbar` says it. `automatic` is what the panes have always done (the library's way:
/// it shows while the history is moved or pointed at and fades after); `always` shows it whenever there is history to scroll; `never` draws none,
/// and the wheel, the keys and a drag in the text still scroll.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollbarSetting {
    #[default]
    Automatic,
    Always,
    Never,
}

impl ScrollbarSetting {
    /// The setting a word names, in any case; what is not one is none.
    pub fn from_word(word: &str) -> Option<ScrollbarSetting> {
        match word.trim().to_ascii_lowercase().as_str() {
            "automatic" | "auto" => Some(ScrollbarSetting::Automatic),
            "always" => Some(ScrollbarSetting::Always),
            "never" => Some(ScrollbarSetting::Never),
            _ => None,
        }
    }

    /// How the file says it.
    pub fn word(self) -> &'static str {
        match self {
            ScrollbarSetting::Automatic => "automatic",
            ScrollbarSetting::Always => "always",
            ScrollbarSetting::Never => "never",
        }
    }
}

impl<'de> Deserialize<'de> for ScrollbarSetting {
    /// A word that is no setting, or a value that is no word, is `automatic` with a note: a scrollbar is not a reason to refuse the whole file.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        Ok(value.as_str().and_then(ScrollbarSetting::from_word).unwrap_or_else(|| {
            note!("config: terminal.scrollbar {value} is not automatic, always or never; automatic is used");
            ScrollbarSetting::Automatic
        }))
    }
}

/// What a click on a link that opens another program (`vscode://`, `slack://`, `ssh://`, `mailto:`) does in a pane, as `[terminal] app_links` says it:
/// `ask` (the usual) names the kind and the address on a card and lets the person answer, `always` opens it at once, `never` leaves it as text. The
/// web and files are not in it: they never ask (`links::apps::door`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppLinks {
    #[default]
    Ask,
    Always,
    Never,
}

impl AppLinks {
    /// The setting a word names, in any case; what is not one is none.
    pub fn from_word(word: &str) -> Option<AppLinks> {
        match word.trim().to_ascii_lowercase().as_str() {
            "ask" => Some(AppLinks::Ask),
            "always" => Some(AppLinks::Always),
            "never" => Some(AppLinks::Never),
            _ => None,
        }
    }

    /// How the file says it.
    pub fn word(self) -> &'static str {
        match self {
            AppLinks::Ask => "ask",
            AppLinks::Always => "always",
            AppLinks::Never => "never",
        }
    }
}

impl<'de> Deserialize<'de> for AppLinks {
    /// A word that is no setting, or a value that is no word, is `ask` with a note: the safest answer, and a link is not a reason to refuse the whole file.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        Ok(value.as_str().and_then(AppLinks::from_word).unwrap_or_else(|| {
            note!("config: terminal.app_links {value} is not ask, always or never; ask is used");
            AppLinks::Ask
        }))
    }
}

/// Where a web link that a click opens in a pane goes, as `[terminal] web_links` says it: `system` (the usual) hands it to the browser of the system, as a link always
/// went, and `cursio` opens it in a tab of Cursio's own Browser, where the page stands beside the work and a link of a pane on a Computer reaches that Computer's own
/// `localhost`. Links to another program and files are not in it (`app_links`, `links::apps::door`): they do what they did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WebLinks {
    #[default]
    System,
    Cursio,
}

impl WebLinks {
    /// The setting a word names, in any case; what is not one is none.
    pub fn from_word(word: &str) -> Option<WebLinks> {
        match word.trim().to_ascii_lowercase().as_str() {
            "system" => Some(WebLinks::System),
            "cursio" => Some(WebLinks::Cursio),
            _ => None,
        }
    }

    /// How the file says it.
    pub fn word(self) -> &'static str {
        match self {
            WebLinks::System => "system",
            WebLinks::Cursio => "cursio",
        }
    }
}

impl<'de> Deserialize<'de> for WebLinks {
    /// A word that is no setting, or a value that is no word, is `system` with a note: the way a link always went, and a link is not a reason to refuse the whole file.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        Ok(value.as_str().and_then(WebLinks::from_word).unwrap_or_else(|| {
            note!("config: terminal.web_links {value} is not system or cursio; system is used");
            WebLinks::System
        }))
    }
}

/// Whether a new Task starts with a Worktree, as `task_worktree` says it (the doors that ask for a Task: `New task...`, the quick entry, an issue or a pull
/// request handed over). `ask` (the usual) starts it with the chip over the field on `New worktree`, which says what that makes and lets a person keep the
/// Task in the folder with a press; `always` keeps the Worktree on and draws no chip; `never` starts the Task in the folder with the chip off, where a
/// person can still turn the Worktree on for that one Task. A plain new Thread has no Worktree whatever this says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TaskWorktree {
    #[default]
    Ask,
    Always,
    Never,
}

impl TaskWorktree {
    /// The setting a word names, in any case; what is not one is none.
    pub fn from_word(word: &str) -> Option<TaskWorktree> {
        match word.trim().to_ascii_lowercase().as_str() {
            "ask" => Some(TaskWorktree::Ask),
            "always" => Some(TaskWorktree::Always),
            "never" => Some(TaskWorktree::Never),
            _ => None,
        }
    }

    /// How the file says it.
    pub fn word(self) -> &'static str {
        match self {
            TaskWorktree::Ask => "ask",
            TaskWorktree::Always => "always",
            TaskWorktree::Never => "never",
        }
    }
}

impl<'de> Deserialize<'de> for TaskWorktree {
    /// A word that is no setting, or a value that is no word, is `ask` with a note: the way every Task started before the key, and a word is not a reason to
    /// refuse the whole file.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        Ok(value.as_str().and_then(TaskWorktree::from_word).unwrap_or_else(|| {
            note!("config: task_worktree {value} is not ask, always or never; ask is used");
            TaskWorktree::Ask
        }))
    }
}

/// Whether a pane's cursor blinks, as `[terminal] cursor_blink` says it. `off` (the usual) never does, as the panes have always been; `on` always
/// does; `auto` does when the program asks for a blinking cursor (`printf '\e[1 q'`, which a shell's own setting may also say).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorBlink {
    #[default]
    Off,
    On,
    Auto,
}

impl CursorBlink {
    /// The setting a word names, in any case; what is not one is none.
    pub fn from_word(word: &str) -> Option<CursorBlink> {
        match word.trim().to_ascii_lowercase().as_str() {
            "off" => Some(CursorBlink::Off),
            "on" => Some(CursorBlink::On),
            "auto" => Some(CursorBlink::Auto),
            _ => None,
        }
    }

    /// How the file says it.
    pub fn word(self) -> &'static str {
        match self {
            CursorBlink::Off => "off",
            CursorBlink::On => "on",
            CursorBlink::Auto => "auto",
        }
    }
}

impl<'de> Deserialize<'de> for CursorBlink {
    /// `true` and `false` are `on` and `off`, as a person may well write them; what else is no setting is `off` with a note, and does not stop
    /// the file.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        let said = match &value {
            toml::Value::Boolean(on) => Some(if *on { CursorBlink::On } else { CursorBlink::Off }),
            other => other.as_str().and_then(CursorBlink::from_word),
        };
        Ok(said.unwrap_or_else(|| {
            note!("config: terminal.cursor_blink {value} is not off, on or auto; off is used");
            CursorBlink::Off
        }))
    }
}

/// What the band round the cells of a pane is painted with, as `[terminal] padding_colour` says it (build108, t2). `background` (the usual) is
/// the pane's own colour, as the band has always been; `extend` carries the colour of the cell at the edge of each row and each column out into
/// it, so that a status line or a panel that a program paints to the edge of the screen runs on to the edge of the pane, where that suits (a
/// lone cell of another colour at the edge is a mark, not a panel, and is left out: `ground::carried_checked`); `extend-always` carries every cell, with
/// none of those checks (b3174). No cell is changed: the colour is the one the cell has, and it is painted beside it (`ground`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaddingColour {
    #[default]
    Background,
    Extend,
    ExtendAlways,
}

impl PaddingColour {
    /// The setting a word names, in any case; what is not one is none.
    pub fn from_word(word: &str) -> Option<PaddingColour> {
        match word.trim().to_ascii_lowercase().as_str() {
            "background" => Some(PaddingColour::Background),
            "extend" => Some(PaddingColour::Extend),
            "extend-always" => Some(PaddingColour::ExtendAlways),
            _ => None,
        }
    }

    /// How the file says it.
    pub fn word(self) -> &'static str {
        match self {
            PaddingColour::Background => "background",
            PaddingColour::Extend => "extend",
            PaddingColour::ExtendAlways => "extend-always",
        }
    }
}

impl<'de> Deserialize<'de> for PaddingColour {
    /// A word that is none of the three is a mistake of the file, with its line (the other keys of the file are read as they are, `Config::parse_keeping_the_good_keys`).
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        value.as_str().and_then(PaddingColour::from_word).ok_or_else(|| {
            serde::de::Error::custom(format!("padding_colour {value} is not \"background\", \"extend\" or \"extend-always\""))
        })
    }
}

/// A colour that the file writes as `"#rrggbb"` or `"#rgb"`, as three bytes (`selection_bg`, `selection_fg`; build108, t3). What is not a colour is a
/// mistake of the file with its line: a pane never guesses at a colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColourSetting(pub [u8; 3]);

impl ColourSetting {
    /// The colour a text names: `#rrggbb` or `#rgb` (each digit twice), in any case, with the `#` or without it; what is not one is none. Only hex
    /// digits count: a sign, a space inside, a letter of another script or an emoji is none (`u8::from_str_radix` alone takes a `+`).
    pub fn from_text(text: &str) -> Option<ColourSetting> {
        let text = text.trim();
        let digits = text.strip_prefix('#').unwrap_or(text);
        if !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }
        let part = |from: usize, len: usize| u8::from_str_radix(&digits[from..from + len], 16).ok();
        match digits.len() {
            6 => Some(ColourSetting([part(0, 2)?, part(2, 2)?, part(4, 2)?])),
            3 => Some(ColourSetting([part(0, 1)? * 17, part(1, 1)? * 17, part(2, 1)? * 17])),
            _ => None,
        }
    }

    /// How the file says it: `#rrggbb`, in lower case.
    pub fn hex(self) -> String {
        let [red, green, blue] = self.0;
        format!("#{red:02x}{green:02x}{blue:02x}")
    }
}

impl<'de> Deserialize<'de> for ColourSetting {
    /// A text that is not a colour is a mistake of the file, with its line (the other keys of the file are read as they are).
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        value
            .as_str()
            .and_then(ColourSetting::from_text)
            .ok_or_else(|| serde::de::Error::custom(format!("{value} is not a color: write it as \"#rrggbb\"")))
    }
}

/// What a tab, and the head of a pane, are called while a program in it sets a title of its own (`OSC 0` and `2`: a shell's prompt, ssh, vim and the
/// agents do), as `[terminal] tab_title` says. `shell` (the usual, which is what the panes have always done) shows the title the program set, when it
/// has set one; `generated` shows the running program and the folder it is in instead, whatever a program sets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabTitle {
    #[default]
    Shell,
    Generated,
}

impl TabTitle {
    /// The choice a word names, in any case; what is not one is none.
    pub fn from_word(word: &str) -> Option<TabTitle> {
        match word.trim().to_ascii_lowercase().as_str() {
            "shell" => Some(TabTitle::Shell),
            "generated" => Some(TabTitle::Generated),
            _ => None,
        }
    }

    /// How the file says it.
    pub fn word(self) -> &'static str {
        match self {
            TabTitle::Shell => "shell",
            TabTitle::Generated => "generated",
        }
    }
}

impl<'de> Deserialize<'de> for TabTitle {
    /// What is neither word is `shell` with a note, and does not stop the file.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        Ok(value.as_str().and_then(TabTitle::from_word).unwrap_or_else(|| {
            note!("config: terminal.tab_title {value} is not shell or generated; shell is used");
            TabTitle::Shell
        }))
    }
}

/// How fast a cursor that blinks does it, as the older `[terminal] cursor_blink_speed` says: `normal` (what the panes have always done: lit for 530 ms and
/// then dark for 530 ms), `slow` (800 ms each), `fast` (300 ms each), or `custom`, which is the time of `cursor_blink_interval`. Settings says it with the time alone (his A1163d:
/// a row of four speeds and a row of the time were one fact twice): it never writes this key and takes it out of the file when the time is changed, and a file that still has it
/// is read as it always was. A file with no speed reads `custom`, so a time that is said alone counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorBlinkSpeed {
    Slow,
    Normal,
    Fast,
    #[default]
    Custom,
}

/// The shortest and the longest time, in milliseconds, that a blinking cursor is lit and then dark (`cursor_blink_interval`).
pub const BLINK_INTERVALS: (u32, u32) = (100, 2000);

/// The time, in milliseconds, that a cursor has always been lit and then dark for: the `normal` speed, and what `cursor_blink_interval` says until
/// it is told otherwise.
pub const BLINK_USUAL_MS: u32 = 530;

impl CursorBlinkSpeed {
    /// The speed a word names, in any case; what is not one is none.
    pub fn from_word(word: &str) -> Option<CursorBlinkSpeed> {
        match word.trim().to_ascii_lowercase().as_str() {
            "slow" => Some(CursorBlinkSpeed::Slow),
            "normal" => Some(CursorBlinkSpeed::Normal),
            "fast" => Some(CursorBlinkSpeed::Fast),
            "custom" => Some(CursorBlinkSpeed::Custom),
            _ => None,
        }
    }

    /// How long the cursor is lit, and then dark, at this speed, in milliseconds: `interval` (held to `BLINK_INTERVALS`) for `custom`.
    pub fn half_ms(self, interval: u32) -> u32 {
        match self {
            CursorBlinkSpeed::Slow => 800,
            CursorBlinkSpeed::Normal => BLINK_USUAL_MS,
            CursorBlinkSpeed::Fast => 300,
            CursorBlinkSpeed::Custom => interval.clamp(BLINK_INTERVALS.0, BLINK_INTERVALS.1),
        }
    }
}

impl<'de> Deserialize<'de> for CursorBlinkSpeed {
    /// What is no speed is `normal` with a note, and does not stop the file.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(deserializer)?;
        Ok(value.as_str().and_then(CursorBlinkSpeed::from_word).unwrap_or_else(|| {
            note!("config: terminal.cursor_blink_speed {value} is not slow, normal, fast or custom; normal is used");
            CursorBlinkSpeed::Normal
        }))
    }
}

/// The least and the most `font.line_height` may be: three quarters of the usual line to twice it, which is where Rex Beta's field (minus 25 to plus 100 per
/// cent of the cell) stops. It was 0.9 to 1.6.
pub const LINE_HEIGHTS: (f32, f32) = (0.75, 2.0);
/// The most families `font.fallback` may name.
pub const MOST_FALLBACKS: usize = 16;

/// The family the panes are drawn in. The one that the file names stays as it is (Menlo, Monaco, Courier New or any other: it is a
/// choice, also when it is the old default); when it names none, it is the first family of this machine's list (`os_fonts`) that `installed` (the
/// families it has, as its text system lists them) has: SF Mono on a Mac, Cascadia Mono on Windows. Where it has none of them it is the last of
/// the list, which every machine of the kind has: Menlo, Consolas. A name that this machine lacks is not asked about here: what a pane does
/// with a family that is missing is `termfont`'s.
pub fn pane_family(named: Option<&str>, installed: &[String]) -> String {
    if let Some(family) = named.map(str::trim).filter(|family| !family.is_empty()) {
        return family.to_string();
    }
    crate::os_fonts::pick(crate::os_fonts::fonts().mono, installed)
}

/// Whether the file names `tab_facts`, whatever it lists (`[]` is a choice too): only then does the list of tabs say a line of facts under a name.
fn names_tab_facts(text: &str) -> bool {
    toml::from_str::<toml::Table>(text).ok().is_some_and(|table| table.contains_key("tab_facts"))
}

/// Whether the file names a family under `[font]`: only then is the family somebody's own choice.
fn names_a_family(text: &str) -> bool {
    toml::from_str::<toml::Table>(text)
        .ok()
        .and_then(|table| table.get("font")?.get("family")?.as_str().map(|family| !family.trim().is_empty()))
        .unwrap_or(false)
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct FontConfig {
    pub family: String,
    /// Whether the file (or `CURSIO_FONT`) names the family. When it does not, `family` is the default (Menlo) until the window has
    /// asked this Mac what it has (`settle_for`), and it stays what the Mac is best at: it is not written to the file.
    #[serde(skip)]
    pub family_named: bool,
    pub size: f32,
    /// The families a glyph that the main font lacks is drawn from, in order (symbols of Nerd Fonts, say). Left out, it
    /// is the Nerd Font symbols that are installed; `[]` is none. Names that are not installed are skipped. Cursio's own
    /// copy of the Nerd Font symbols (`termfont::symbols`) comes last of them, unless the list is `[]`. Emoji and
    /// CJK come from the system's own list, which follows this one.
    pub fallback: Option<Vec<String>>,
    /// Whether the programming ligatures of the font (`->` `!=` `===`) are formed. Left out, it follows the family:
    /// on for the ones that are made for them (JetBrains Mono, Fira Code ...), off for the rest.
    pub ligatures: Option<bool>,
    /// The height of a line as a multiple of what the panes have always used (1.32 of the font size): 1.0 moves nothing.
    pub line_height: f32,
    /// light, regular or medium, or a number from 100 to 900. Read as it always was while `stroke_weight` is not in the file, never written by Settings (his A1163d: `stroke_weight` is the one
    /// row of how thick the strokes are).
    pub weight: FontWeight,
    /// The face of the family that the text is set in, by the name a font menu gives it (`"Regular"`, `"Italic"`, `"Light"`, `"Light Italic"`, `"Book"`): what is read from
    /// it is the weight and the lean of that face, which is all the text system chooses a face by. Said, it wins over `weight`; left out or empty, `weight` decides and
    /// the letters stand upright, as they always did. It is kept in the form `font_face::name_of` gives.
    pub style: String,
    /// How wide a cell is drawn, as a share of the width the font gives it (`"110%"`) or in points more or less (`"+1pt"`): 80 to 130
    /// percent. The text stands in the middle of its cell.
    pub cell_width: CellWidth,
    /// off, light or strong: a second stroke laid beside the text, a quarter or a half of a device pixel to its right. Read as it always was while `stroke_weight` is not in the file, never written
    /// by Settings.
    pub thicken: Thicken,
    /// off, light or strong: the text is drawn one or two steps of a hundred lighter than `weight` says, in the lighter face of a family that has one. Read as `thicken` is, never written by Settings.
    pub thin: Thin,
    /// How thick the strokes of the text are: `thinner`, `normal` or `thicker` (his A1163d, the one row of what `weight`, `thicken` and `thin` said in three). Said, it is the whole word: the three older
    /// keys are not looked at; left out, they are read as they always were (`stroke`).
    pub stroke_weight: Option<StrokeWeight>,
    /// Whether a family that has no bold face, or no italic one, gets them drawn by hand (Rex Beta's `Force bold and italic styles`): the text laid twice a little apart for bold, the
    /// letters leaned in steps for italic. Off unless the file says so; a family that has the faces is not changed either way. Read, never written by Settings: `bold_italic = "drawn"` says it
    /// in the one row of the faces (his A1163d).
    pub force_styles: bool,
    /// both, drawn, bold, italic or neither: which of the bold and italic faces of the font a pane draws a program's bold and italic text in, and `drawn` that the ones the family has no face for
    /// are made by hand. Both is what a pane has always drawn.
    pub bold_italic: BoldItalic,
    /// The family that the code of a Thread, its diffs and the files that are previewed are set in. Left out, or empty, it is `family`: the code is set in
    /// the letters of the panes, as it always was.
    pub code_family: String,
    /// How large that code is drawn, as a share of what it has always been: 100 moves nothing, 70 to 200 percent.
    pub code_size: f32,
}

impl Default for FontConfig {
    fn default() -> Self {
        FontConfig {
            family: crate::os_fonts::default_mono().to_string(),
            family_named: false,
            size: 13.0,
            fallback: None,
            ligatures: None,
            line_height: 1.0,
            weight: FontWeight::Regular,
            style: String::new(),
            cell_width: CellWidth::default(),
            thicken: Thicken::default(),
            thin: Thin::default(),
            stroke_weight: None,
            force_styles: false,
            bold_italic: BoldItalic::default(),
            code_family: String::new(),
            code_size: 100.0,
        }
    }
}

/// The least and the most `font.code_size` may be, in per cent of the size that the code of a Thread, a diff and a previewed file have always had.
pub const CODE_SIZES: (f32, f32) = (70.0, 200.0);

impl FontConfig {
    /// How thick the strokes are, as the row of Settings says it: the word of `stroke_weight`, or what the three older keys come to while it is not in the file (`StrokeWeight::from_old`: each is read
    /// once, here, and none is written again).
    pub fn stroke(&self) -> StrokeWeight {
        self.stroke_weight.unwrap_or_else(|| StrokeWeight::from_old(self.weight.number(), self.thicken, self.thin))
    }

    /// How much lighter than the weight the text is drawn, on the scale of the text system, and the second stroke laid beside it: from the word of `stroke_weight` where the file says one, and from
    /// `thin` and `thicken` as they always were where it does not. The weight itself is what `weight` says, unless the word is said, which stands for the usual one.
    pub fn strokes(&self) -> (FontWeight, u16, Thicken) {
        match self.stroke_weight {
            Some(word) => (FontWeight::Regular, word.lighter_by(), word.thicken()),
            None => (self.weight, self.thin.steps(), self.thicken),
        }
    }

    /// The faces of a bold and italic text: the word that stands for them (`BoldItalic::shown`: `drawn` for `both` with the older switch `force_styles` on, the word of the file otherwise), and whether the
    /// ones the family has no face for are made by hand (`bold_italic = "drawn"`, or the older `force_styles`).
    pub fn faces(&self) -> (BoldItalic, bool) {
        (self.bold_italic.shown(self.force_styles).unwrap_or(self.bold_italic), self.bold_italic.made_by_hand(self.force_styles))
    }

    /// The family that code is set in: the one the file names for it, and the family of the panes where it names none.
    pub fn code_mono(&self) -> &str {
        let named = self.code_family.trim();
        if named.is_empty() { &self.family } else { named }
    }

    /// How much larger code is drawn than it always was, as a multiple: 1.0 where `code_size` is 100.
    pub fn code_share(&self) -> f32 {
        self.code_size / 100.0
    }

    /// A family that nobody named is the one this Mac is best at (`pane_family`). The window calls it, since only a window can
    /// ask the text system what the Mac has; a config that names its family is left as it is.
    pub fn settle_for(&mut self, installed: &[String]) {
        if !self.family_named {
            self.family = pane_family(None, installed);
        }
    }

    /// What is wrong with the file's words is put right here, and said once in the log: a number that is not a number
    /// or is out of its range, a list that is too long or has a name twice.
    fn settle(&mut self) {
        // `clamp` hands a NaN back as it is (TOML has `nan`), and a NaN size makes every cell one pixel wide and high.
        if self.size.is_nan() {
            let usual = Self::default().size;
            note!("config: font.size {} is not a number; {usual} is used", self.size);
            self.size = usual;
        }
        self.size = self.size.clamp(6.0, 72.0);
        if !self.line_height.is_finite() {
            note!("config: font.line_height {} is not a number; 1.0 is used", self.line_height);
            self.line_height = 1.0;
        } else if !(LINE_HEIGHTS.0..=LINE_HEIGHTS.1).contains(&self.line_height) {
            let clamped = self.line_height.clamp(LINE_HEIGHTS.0, LINE_HEIGHTS.1);
            note!("config: font.line_height {} is outside {} to {}; {clamped} is used", self.line_height, LINE_HEIGHTS.0, LINE_HEIGHTS.1);
            self.line_height = clamped;
        }
        let kept = self.cell_width.within();
        if kept != self.cell_width {
            note!(
                "config: font.cell_width {} is outside {} to {} percent of the font's width; {} is used",
                self.cell_width.word(),
                CELL_WIDTH_PERCENT.0,
                CELL_WIDTH_PERCENT.1,
                kept.word()
            );
            self.cell_width = kept;
        }
        // A face is kept by the one name that `font_face` gives it, so that the row in Settings knows which one is chosen; a name that is none is left out.
        let named = self.style.trim().to_string();
        match crate::font_face::parse(&named) {
            _ if named.is_empty() => self.style.clear(),
            Some(face) => self.style = crate::font_face::name_of(face),
            None => {
                note!("config: font.style {named:?} is not the name of a face (Regular, Italic, Light, Light Italic, Book, Medium, Bold ...); font.weight is used");
                self.style.clear();
            }
        }
        if !self.code_size.is_finite() {
            note!("config: font.code_size {} is not a number; 100 is used", self.code_size);
            self.code_size = 100.0;
        } else if !(CODE_SIZES.0..=CODE_SIZES.1).contains(&self.code_size) {
            let clamped = self.code_size.clamp(CODE_SIZES.0, CODE_SIZES.1);
            note!("config: font.code_size {} is outside {} to {} percent; {clamped} is used", self.code_size, CODE_SIZES.0, CODE_SIZES.1);
            self.code_size = clamped;
        }
        if let Some(names) = self.fallback.as_mut() {
            let mut seen = std::collections::HashSet::new();
            names.retain_mut(|name| {
                *name = name.trim().to_string();
                !name.is_empty() && !name.contains(char::is_control) && seen.insert(crate::fold::lower(name))
            });
            if names.len() > MOST_FALLBACKS {
                note!("config: font.fallback names {} families; the first {MOST_FALLBACKS} are used", names.len());
                names.truncate(MOST_FALLBACKS);
            }
        }
    }
}

/// Which Option key sends Alt (an Escape before the key, as shells and editors expect) and which types the characters of the layout (an å, an
/// é, the @ of a German keyboard): `[terminal] option_as_meta`. The file's `true` is `alt` and its `false` is `special`, which are what the
/// key has always said; the words `left` and `right` name the one Option key that is Alt while the other types characters, and `auto` is Alt
/// except where the layout puts a plain sign under Option. A file that does not say gets `auto` (b1423; the panes did `alt` until then, and on a
/// layout with no plain sign under Option the two are the same: every Option key sends Alt as before). It is not `special`, which would take
/// every Alt shortcut of a shell and of an agent (alt-b, alt-f, alt-backspace, alt-enter) from the person who never chose.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OptionKey {
    /// Both Option keys send Alt.
    Alt,
    /// Neither does: Option types the characters of the layout.
    Special,
    /// The left Option key sends Alt and the right one types the characters of the layout.
    Left,
    /// The right Option key sends Alt and the left one types the characters of the layout.
    Right,
    /// Alt, except for a key that types a plain sign (`@`, `[`, `|` ...) under Option on this layout: the layout decides at each press. What a
    /// file that does not say gets.
    #[default]
    Auto,
}

impl OptionKey {
    /// The choice a word names, in any case; what is not one is none. `both`, `on` and `true` are the old words for `alt`, and `off`, `none` and
    /// `false` for `special`: a file written for an older Cursio reads as it did.
    pub fn from_word(word: &str) -> Option<OptionKey> {
        match word.trim().to_ascii_lowercase().as_str() {
            "alt" | "both" | "on" | "true" => Some(OptionKey::Alt),
            "special" | "off" | "none" | "false" => Some(OptionKey::Special),
            "left" => Some(OptionKey::Left),
            "right" => Some(OptionKey::Right),
            "auto" => Some(OptionKey::Auto),
            _ => None,
        }
    }

    /// What a value of the file says: a yes or no is `alt` or `special`, a word is read by `from_word`, anything else is none.
    pub fn from_value(value: &toml::Value) -> Option<OptionKey> {
        match value {
            toml::Value::Boolean(on) => Some(if *on { OptionKey::Alt } else { OptionKey::Special }),
            toml::Value::String(word) => OptionKey::from_word(word),
            _ => None,
        }
    }

    /// How the file says it. `alt` and `special` are written as the yes and no that every Cursio reads (`Pick::OptionKey`).
    pub fn word(self) -> &'static str {
        match self {
            OptionKey::Alt => "alt",
            OptionKey::Special => "special",
            OptionKey::Left => "left",
            OptionKey::Right => "right",
            OptionKey::Auto => "auto",
        }
    }

    /// Whether an Option key is ever Alt: the old yes or no that `option_as_meta` was.
    pub fn is_alt_somewhere(self) -> bool {
        self != OptionKey::Special
    }
}

fn parse_option_as_meta_value(value: &toml::Value) -> Option<bool> {
    OptionKey::from_value(value).map(OptionKey::is_alt_somewhere)
}

fn deserialize_option_as_meta<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = toml::Value::deserialize(deserializer)?;
    parse_option_as_meta_value(&value)
        .ok_or_else(|| serde::de::Error::custom("option_as_meta expects true, false, \"alt\", \"special\", \"left\", \"right\" or \"auto\" (\"on\", \"off\", \"both\" and \"none\" are read as before)"))
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct TerminalConfig {
    /// Lines kept above the screen. A pane so wide that this many lines would take more than a quarter of a gigabyte of memory keeps
    /// fewer: the 10,000 lines of the default are kept whole up to 1,118 columns, 100,000 lines up to 111.
    pub scrollback: usize,
    /// Whether Option sends Escape-prefixed keys, as shells expect.
    #[serde(deserialize_with = "deserialize_option_as_meta")]
    pub option_as_meta: bool,
    /// Whether the pane flashes when a program rings the bell.
    pub visual_bell: bool,
    /// Whether what the mouse selects is copied as soon as it is let go,
    /// without a ⌘C.
    pub copy_on_select: bool,
    /// Whether text in a pane whose colour is too close to its background is lifted to a gentle contrast floor.
    #[serde(alias = "min_contrast")]
    pub terminal_min_contrast: bool,
    /// Whether pasting two or more lines when bracketed paste is off asks for confirmation first.
    pub paste_confirm: bool,
    /// Whether zsh writes each command to its history file as it is run, and
    /// not only when the shell ends: a shell that lives for days would never
    /// write. It is for the panes that are started after it is set.
    pub history_at_once: bool,
    /// Where the commands that were run are read from, when the shell keeps
    /// them somewhere that cannot be told. Empty is where the shell does.
    pub history_file: String,
    /// Whether the rest of a command is shown, in grey, after what is typed
    /// at the prompt, from the commands that were run before.
    pub suggest: bool,
    /// Whether Tab at a zsh or fish prompt opens a list of what the line can
    /// be completed with (flags, subcommands, folders), with what each is for.
    /// The aliases of the user's zsh are known to it.
    pub tab_menu: bool,
    /// Whether a zsh, bash or fish that Cursio starts in a pane is made to say where its prompts and the output of its
    /// commands are (see `shellint`): it is started with a startup file of Cursio's that reads the person's own first.
    pub shell_integration: bool,
    /// Whether a pane whose shell says where its commands are shows them as blocks: a mark in the margin of each, what it
    /// ended with, and what can be done with it (see `cmdblocks`).
    pub command_blocks: bool,
    /// Whether historical multi-line prompts (`OSC 133;A` .. `OSC 133;B` .. `OSC 133;C`) are collapsed into a compact
    /// single-line header (`❯ <command>` on the left, `cwd · git branch · duration · exit code` on the right) once a
    /// command is executed, while keeping the active prompt in full multi-line fidelity.
    pub transient_prompts: bool,
    /// Whether a command that ran for more than ten seconds and ended while the window was not in front is told to the
    /// person, as a notification.
    pub notify_commands: bool,
    /// How many lines of each pane the session server keeps on disk (the history and the screen, with their styles), so
    /// that a pane that ended with the server is shown as it was in the pane that replaces it. 0 keeps nothing.
    pub scrollback_saved: usize,
    /// Whether the session server keeps a tape of each pane that an agent is in: what the pane printed and the sizes it had, for the last hour
    /// and at the most 64 MB for each pane, so that the screen as it stood some minutes ago can be built again (`pane_tape`). What is typed is never
    /// kept. Off, nothing is kept and what was kept is taken away.
    pub pane_tape: bool,
    /// Optional `[terminal] resume_agents` alias for top-level `resume_agents`.
    #[serde(default)]
    pub resume_agents: Option<bool>,
    /// How far one turn of the mouse wheel scrolls a pane, as a factor of what it has always done: 1 is that, 2 is twice as far, 0.5
    /// half as far. It is held to `SCROLL_SPEED_RANGE`. Option held on the wheel scrolls five times as far again (`wheel`).
    pub scroll_speed: f32,
    /// Whether a pane scrolls by the pixel and not a whole row at a time: a trackpad follows the fingers to the point and settles on a
    /// row within 150 ms of the last of them, and a mouse wheel that has notches glides over about 120 ms to each step. A program that
    /// has the mouse, or its own screen, still gets whole rows, and a window that is asked for less motion (`widgets::moves`) scrolls whole
    /// rows too. Off, a pane moves a row at a time as it always did (`wheel`, `view::smooth`).
    pub smooth_scroll: bool,
    /// For a PC keyboard on a Mac whose Control and Command the system has swapped (Karabiner): takes the swap back inside Cursio, for what
    /// a pane is sent and for the shortcuts of the window (`swap_keys`). It is read once, when Cursio starts.
    pub swap_ctrl_cmd: bool,
    /// The shape of the cursor of a pane: what the program asks for (`auto`), or a shape that stays whatever it asks for.
    pub cursor_shape: CursorShapeSetting,
    /// Whether the cursor of a pane blinks: never (`off`), always (`on`), or when the program asks for it (`auto`).
    pub cursor_blink: CursorBlink,
    /// Whether a cursor that blinks fades (in over 100 ms, out over 250 ms) and does not switch. It does nothing where the cursor does not blink.
    pub cursor_fade: bool,
    /// Whether a cursor that jumped (to another row, or more than three cells along its own) leaves a short trail of fading cells behind it for 160 ms
    /// (`cursor_trail`, `build186` l3): off unless the file says on. Where motion is not wanted it leaves none.
    pub cursor_trail: bool,
    /// The look of that trail (`cursor_trail_style`): the cells, as it always was, or one of nine named looks. It does nothing while `cursor_trail` is off.
    pub cursor_trail_style: TrailStyle,
    /// Whether a cursor that is drawn solid has a soft glow behind it in its own colour, which brightens for about half a second when the keyboard comes to the pane
    /// (`cursor_glow`, b2511): off unless the file says on. Where motion is not wanted the glow stays and does not flash.
    pub cursor_glow: bool,
    /// Whether a cursor that moves goes from its cell to the next on the window's own ease, in 50 to 120 ms (the farther, the longer), and does not stand on one and then on the
    /// other (`cursor_glide`): off unless the file says on. Where motion is not wanted, on a program's own screen, past a few rows and from far along a line to another, it jumps as it always did.
    pub cursor_glide: bool,
    /// Whether a trackpad may pull a pane a little past the top of its history and past the live screen (24 points at the most), which
    /// springs back within 250 ms of the fingers' lifting. It needs `smooth_scroll`, and a program's own screen is never pulled.
    pub overscroll: bool,
    /// Whether a pane on another computer shows what is typed at once, dim and underlined, while the link takes more than 80 ms: at a
    /// shell prompt that says where it is (OSC 133), and in a program once it echoed the first letter that was typed. The host's own
    /// echo takes its place, and nothing is ever shown for a key the program does not echo, for a password, for a control key or for
    /// a paste (`echo_ahead`). Never on this Mac.
    pub remote_echo: bool,
    /// The older key, one number for both of the two below: the room round the text of a pane, in points, 0 to 48 (`PADDING_RANGE`). The sides are as
    /// it says and the bottom has 2 less (`padding_of` and `bottom_room` say how a number is read). It is read only for the number that `padding_x`
    /// or `padding_y` does not say (`room_x`, `room_y`), and only where a file says it at all: a file that says nothing has the usual room
    /// (`PADDING_USUAL` and `PADDING_Y_USUAL`), which is not the room that this key's own number would give. A Thread has the room it always had.
    #[serde(default)]
    pub padding: Option<f32>,
    /// The room at the two sides of the text of a pane, in points, 0 to 48 (b3174). Not said: what `padding` says, else `PADDING_USUAL`.
    #[serde(default)]
    pub padding_x: Option<f32>,
    /// The room under the last row of a pane's text, in points, 0 to 48 (b3174). Not said: 2 less than what `padding` says, else `PADDING_Y_USUAL`.
    /// (Over the first row is the pane's head, which has its own room.)
    #[serde(default)]
    pub padding_y: Option<f32>,
    /// Whether the palette lists its command that formats the JSON that a command block printed (`lens_json`, on unless the file says not). Off hides only
    /// that door: a lens starts when it is asked for, and one that is at work on a block keeps its way back.
    pub lens_json: bool,
    /// The same for the palette's command that folds the frames of a stack trace (`lens_stacktrace`).
    pub lens_stacktrace: bool,
    /// The same for the palette's command that folds a long output (`lens_long`).
    pub lens_long: bool,
    /// When the bar over a pane's history is drawn: `automatic` (as it always was), `always` or `never` (`scrollbar`).
    pub scrollbar: ScrollbarSetting,
    /// Whether the padding of a pane and its head take the colour of a program that paints its whole screen in one: while a program is on its
    /// alternate screen (an editor, a file manager) and every cell of the edge of the screen has the same background, the band round it and
    /// the head are that colour, and the pane's own colour is back the moment the program leaves (`ground`). Off, they are the pane's own.
    pub match_program_background: bool,
    /// Whether the head of a pane wears that colour with the band (b3174: the head's own switch, on as the head always was). Off, the head keeps
    /// the pane's own colour while the band follows the program. It does nothing while `match_program_background` is off.
    pub match_program_head: bool,
    /// What the band round the cells of a pane is painted with: the pane's own colour (`background`), or the colour of the cell at the edge of each
    /// row and each column (`extend`). The band's corners stay the pane's own colour.
    pub padding_colour: PaddingColour,
    /// Whether the corners of a selection are round (`selection_look`): where the outline of the whole selection turns, and square where one line lies
    /// on another. Off, they are square, as they have always been.
    pub selection_round: bool,
    /// The colour of the fill of a selection, `"#rrggbb"`; none is the look's own. A colour that cannot be told from the pane's colour, or that the pane's
    /// text does not read on, is not used (`selection_look::verdict`), and the Settings page says why beside the field.
    pub selection_bg: Option<ColourSetting>,
    /// The colour of selected text, `"#rrggbb"`; none keeps each cell's own. A colour that does not read on the fill is not used.
    pub selection_fg: Option<ColourSetting>,
    /// Whether a selection takes the colours of the cells it covers (`selection_look`): the fill is the colour of each cell's text and the text is the colour
    /// the cell stands on, as reverse video does it. A colour of the person's own (`selection_bg`, `selection_fg`) is kept for its part, and a cell where the
    /// reversed pair would not read has the look's own selection. Off, the look's own selection is drawn, as it always was.
    pub selection_reverse: bool,
    /// Which Option key is Alt (`OptionKey`), as `option_as_meta` says it in a word; `auto` where the file does not say. `option_as_meta` above stays the
    /// old yes or no (false for `special`), and `option()` is what a pane goes by.
    #[serde(skip)]
    pub option_key: OptionKey,
    /// The older word for how fast a cursor that blinks does it: `slow`, `normal` (as it always was), `fast`, or `custom` (the time of `cursor_blink_interval`: what a file with no word reads).
    /// Read, never written by Settings.
    pub cursor_blink_speed: CursorBlinkSpeed,
    /// The time, in milliseconds, that a blinking cursor is lit and then dark when the speed is `custom`: 100 to 2000 (`BLINK_INTERVALS`).
    pub cursor_blink_interval: u32,
    /// Whether the cells that were copied light up for a moment (`copy_flash`: on unless the file says not). The `Copied` note is said either way.
    pub copy_flash: bool,
    /// What a click on a link that opens another program does (`app_links`: `ask` unless the file says otherwise): the card that asks, the open at once, or
    /// the link left as text. The kinds that were answered `Always open this kind` are not here but in the layout file (`State::trusted_link_schemes`).
    pub app_links: AppLinks,
    /// Where a web link that a click opens goes (`web_links`: `system` unless the file says otherwise): the browser of the system, or a tab of Cursio's own Browser.
    pub web_links: WebLinks,
    /// What a tab and the head of a pane are called while a program sets a title of its own: that title (`shell`, as it has always been) or the
    /// running program and its folder (`generated`). A name that was typed, and one that an agent gave, win over both.
    pub tab_title: TabTitle,
    /// Whether the colour of text that a program chose with 24 bits or from the 256-colour table is replaced by the nearest of the scheme's sixteen
    /// (`force_palette`: off unless the file says it is on). The minimum contrast is applied after it, and is included while this is on.
    pub force_palette: bool,
    /// Whether colours 16 to 255 of a program's 256-colour palette are made from the look in use, in place of xterm's fixed cube and greys
    /// (`extended_palette`, build118 t3; as Ghostty's `palette-generate`). The sixteen of ANSI and a program's 24-bit colours are never changed. This one switch is for every
    /// look, light and dark, unless one of the next two says otherwise for its family (b3499). On unless the file says off, as Rex Beta's own rows (`Use extended theme palette`)
    /// are on when nothing was saved: a window with no word about it shows the look's own colours 16 to 255, and a file that says `false` keeps xterm's fixed ones.
    pub extended_palette: bool,
    /// The same for the dark looks alone (`extended_palette_dark`, b3499; Rex Beta's own switches are one for each family): what the file says of them, or nothing, and then
    /// `extended_palette` is their word. Read through `extended_palette_for`.
    pub extended_palette_dark: Option<bool>,
    /// The same for the light looks alone (`extended_palette_light`, b3499), read through `extended_palette_for` too.
    pub extended_palette_light: Option<bool>,
    /// Whether `Insert recent path...` also lists the paths that the commands you ran named (`recent_paths::recent`), after the folders your panes
    /// are in, and keeps the paths you put into a pane through it (`recent_paths::chosen`) to list them first. Off, it lists the folders of the panes only,
    /// the record of the commands is not read for it and no path you put in is kept.
    pub recent_paths: bool,
    /// Whether the last line of a shell's screen stays against the lower edge while the pane's height is dragged, and the history comes into view or
    /// goes out at the top by the point (`resize_anchors_bottom`; on unless the file says not). Off, the screen jumps by a row at a time as it always did.
    pub resize_anchors_bottom: bool,
    /// Whether the lines glide to their new places where a change of height moves them on the screen (`resize_slides_rows`; off unless asked for).
    pub resize_slides_rows: bool,
    /// What a change of width does to the text (`resize_rewrap`): `off` wraps it in its new places at once, as it always did; `cross-fade` (the default)
    /// takes a new width a few times a second while the pane is dragged, and dissolves the old lines into the new at each.
    pub resize_rewrap: ResizeRewrap,
    /// Whether the window is drawn in the screen's own colours, which on a Mac is the wide Display P3 gamut (`display_p3`; Rex Beta's `Use Display P3 color space`): the colours of
    /// the look and the 24-bit colours of a program are read as P3, which is what Cursio has always drawn there, so a vivid red stays vivid. Off, the Mac is told to match them as
    /// sRGB, the colours of a web page: duller on a wide screen, the same on a screen that is sRGB already. On unless the file says otherwise; only a Mac has the choice.
    pub display_p3: bool,
    /// Whether a program is told the size of its pane only once the size has stood still for a moment (`smooth_resize`, b3500; Rex Beta's `Smooth terminal resizing`), in place of every
    /// size that a drag of a divider or of the window's edge passes. The text that the window shows follows the edge at each frame either way. Off unless the file says on.
    pub smooth_resize: bool,
    /// Whether an Option-click (Alt-click on a PC) at a shell prompt takes the cursor of the line being typed to the cell that was clicked, by the arrow keys that would take it there
    /// (`alt_click_moves_cursor`, b3631; Cursor's `terminal.integrated.altClickMovesCursor`). On unless the file says off.
    pub alt_click_moves_cursor: bool,
    /// Where the text of a pane stands when the pane is not a whole number of rows tall (`grid_anchor`, b3505, experimental): `top` keeps the spare height under the last row, as it always was,
    /// and `bottom` puts it above the first, so that the last row keeps its place against the foot of the pane. The program is told no other size for it.
    pub grid_anchor: GridAnchor,
}

impl TerminalConfig {
    /// Whether colours 16 to 255 are made from the look when the look in use is of the dark family (`dark`) or of the light one: the word the file says for that family
    /// (`extended_palette_dark`, `extended_palette_light`), and where it says none, `extended_palette`, which is what the one switch has always been (b3499).
    pub fn extended_palette_for(&self, dark: bool) -> bool {
        (if dark { self.extended_palette_dark } else { self.extended_palette_light }).unwrap_or(self.extended_palette)
    }

    /// The Option key's choice as a pane goes by it: a `false` in `option_as_meta` is always `special` (the environment's `CURSIO_OPTION_AS_META=0`
    /// sets only that), and a `true` with no side said is `alt`.
    pub fn option(&self) -> OptionKey {
        match (self.option_as_meta, self.option_key) {
            (false, _) => OptionKey::Special,
            (true, OptionKey::Special) => OptionKey::Alt,
            (true, key) => key,
        }
    }

    /// How long a blinking cursor is lit, and then dark, as the speed and the interval say it, in milliseconds.
    pub fn blink_half_ms(&self) -> u32 {
        self.cursor_blink_speed.half_ms(self.cursor_blink_interval)
    }

    /// The room at the two sides of a pane's text, in points and held to its range: `padding_x`, else the older `padding`, else `PADDING_USUAL`. An
    /// older `padding` that is not a number is as if it were not said.
    pub fn room_x(&self) -> f32 {
        match (self.padding_x, self.padding) {
            (Some(asked), _) => padding_of(asked),
            (None, Some(older)) if older.is_finite() => padding_of(older),
            _ => PADDING_USUAL,
        }
    }

    /// The room under the last row of a pane's text, in points and held to its range: `padding_y`, else what the older `padding` always gave the
    /// bottom (2 less than the sides), else `PADDING_Y_USUAL`. An older `padding` that is not a number is as if it were not said.
    pub fn room_y(&self) -> f32 {
        match (self.padding_y, self.padding) {
            (Some(asked), _) => padding_y_of(asked),
            (None, Some(older)) if older.is_finite() => bottom_room(padding_of(older)),
            _ => PADDING_Y_USUAL,
        }
    }

    /// Whether the room round the text of a pane is other than the usual one, as the sides and the bottom come out (`room_x`, `room_y`): what the
    /// Reset line of the Terminal page is shown for.
    pub fn room_is_changed(&self) -> bool {
        (self.room_x(), self.room_y()) != (PADDING_USUAL, PADDING_Y_USUAL)
    }
}

/// The least and the most that `scroll_speed` may be: a quarter of what the wheel scrolls, to five times as much (Tern's 25 to 500 per cent).
pub const SCROLL_SPEED_RANGE: (f32, f32) = (0.25, 5.0);

/// `scroll_speed` as the wheel can use it: held to `SCROLL_SPEED_RANGE`, and the usual 1 for what is not a number (`inf` and `nan` are numbers in TOML).
pub fn scroll_speed_of(asked: f32) -> f32 {
    if asked.is_finite() { asked.clamp(SCROLL_SPEED_RANGE.0, SCROLL_SPEED_RANGE.1) } else { 1.0 }
}

/// The five steps that Settings offers for `scroll_speed`, with their names: a quarter, a half, as it always was, twice and four times.
/// The file may say any number in `SCROLL_SPEED_RANGE`; the page lights the step nearest to it (`scroll_speed_step`).
pub const SCROLL_SPEED_STEPS: [(&str, f32); 5] = [(tr_const!("Slowest"), 0.25), (tr_const!("Slow"), 0.5), (tr_const!("Normal"), 1.0), (tr_const!("Fast"), 2.0), (tr_const!("Fastest"), 4.0)];

/// The step of `SCROLL_SPEED_STEPS` that a `scroll_speed` is nearest to, by its ratio: 1.4 is nearer to 1 than to 2 (1.4 over 1 is less
/// than 2 over 1.4), 3 is nearer to 4 than to 2.
pub fn scroll_speed_step(speed: f32) -> f32 {
    let speed = scroll_speed_of(speed);
    let ratio = |step: f32| (speed / step).max(step / speed);
    SCROLL_SPEED_STEPS.iter().map(|(_, step)| *step).min_by(|a, b| ratio(*a).total_cmp(&ratio(*b))).unwrap_or(1.0)
}

/// The least and the most `terminal.padding_x` and `padding_y` may be, in points. The most is 48, where Rex Beta's field stops; it was 24.
pub const PADDING_RANGE: (f32, f32) = (0.0, 48.0);

/// What `terminal.padding_x` is when the file says nothing and the older `padding` does not either: 10 points at the sides of a pane's text, Rex
/// Beta's room. The panes had 12 until the room was two numbers, and a file that says `padding` keeps what that key always gave.
pub const PADDING_USUAL: f32 = 10.0;

/// `terminal.padding_x` as a pane can use it: held to `PADDING_RANGE`, and the usual room for what is not a number (`inf` and `nan` are numbers in TOML).
pub fn padding_of(asked: f32) -> f32 {
    if asked.is_finite() { asked.clamp(PADDING_RANGE.0, PADDING_RANGE.1) } else { PADDING_USUAL }
}

/// The room under the last row of a pane for the older `padding` at the sides: 2 points less than the sides, as that key always gave (12 and 10).
pub fn bottom_room(padding: f32) -> f32 {
    (padding - 2.0).max(0.0)
}

/// What `terminal.padding_y` is when the file says nothing and the older `padding` does not either: 6 points under the last row of a pane's text,
/// Rex Beta's room (the panes had 10 until the room was two numbers).
pub const PADDING_Y_USUAL: f32 = 6.0;

/// `terminal.padding_y` as a pane can use it: held to `PADDING_RANGE`, and the usual room for what is not a number (`inf` and `nan` are numbers in TOML).
pub fn padding_y_of(asked: f32) -> f32 {
    if asked.is_finite() { asked.clamp(PADDING_RANGE.0, PADDING_RANGE.1) } else { PADDING_Y_USUAL }
}

/// Which of the lenses over a command block's output have their doors shown (`terminal.lens_*`). A lens never starts by itself, so a lens whose
/// door is hidden does nothing at all until the person turns it on again; one that is at work on a block keeps the line that undoes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LensDoors {
    pub json: bool,
    pub stacktrace: bool,
    pub long: bool,
}

impl Default for LensDoors {
    fn default() -> Self {
        LensDoors { json: true, stacktrace: true, long: true }
    }
}

impl LensDoors {
    /// What `[terminal]` says of them.
    pub fn of(terminal: &TerminalConfig) -> LensDoors {
        LensDoors { json: terminal.lens_json, stacktrace: terminal.lens_stacktrace, long: terminal.lens_long }
    }
}

impl Default for TerminalConfig {
    fn default() -> Self {
        TerminalConfig {
            scrollback: 10_000,
            option_as_meta: true,
            visual_bell: true,
            copy_on_select: false,
            terminal_min_contrast: true,
            paste_confirm: true,
            history_at_once: true,
            history_file: String::new(),
            suggest: true,
            tab_menu: true,
            shell_integration: true,
            command_blocks: true,
            transient_prompts: false,
            notify_commands: false,
            scrollback_saved: crate::scrollsave::DEFAULT_LINES,
            pane_tape: true,
            resume_agents: None,
            scroll_speed: 1.0,
            smooth_scroll: false,
            swap_ctrl_cmd: false,
            cursor_shape: CursorShapeSetting::Auto,
            cursor_blink: CursorBlink::Off,
            cursor_fade: true,
            cursor_trail: false,
            cursor_trail_style: TrailStyle::default(),
            cursor_glow: false,
            cursor_glide: false,
            overscroll: false,
            remote_echo: true,
            padding: None,
            padding_x: None,
            padding_y: None,
            lens_json: true,
            lens_stacktrace: true,
            lens_long: true,
            scrollbar: ScrollbarSetting::Automatic,
            match_program_background: false,
            match_program_head: true,
            padding_colour: PaddingColour::Background,
            selection_round: false,
            selection_bg: None,
            selection_fg: None,
            selection_reverse: false,
            option_key: OptionKey::Auto,
            cursor_blink_speed: CursorBlinkSpeed::Custom,
            cursor_blink_interval: BLINK_USUAL_MS,
            copy_flash: true,
            app_links: AppLinks::Ask,
            web_links: WebLinks::System,
            tab_title: TabTitle::Shell,
            force_palette: false,
            extended_palette: true,
            extended_palette_dark: None,
            extended_palette_light: None,
            recent_paths: true,
            resize_anchors_bottom: true,
            resize_slides_rows: false,
            resize_rewrap: ResizeRewrap::default(),
            display_p3: true,
            smooth_resize: false,
            alt_click_moves_cursor: true,
            grid_anchor: GridAnchor::Top,
        }
    }
}

/// The most that the file may ask of the window at a first start, in points: the biggest real screen, an 8K display at one point to the
/// pixel (7,680 by 4,320). `inf` and `1e30` are numbers in TOML, and a window of that size is not one the system can make.
pub const WINDOW_MOST: (f32, f32) = (7680.0, 4320.0);

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct WindowConfig {
    pub width: f32,
    pub height: f32,
}

impl Default for WindowConfig {
    fn default() -> Self {
        WindowConfig {
            width: 1180.0,
            height: 760.0,
        }
    }
}

/// A program that the palette can start in a new pane.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct AgentConfig {
    pub name: String,
    /// The command line, as it would be typed.
    pub command: String,
}

/// One `[[acp_agent]]`: an agent of the user's own that speaks the Agent Client Protocol, which Cursio chats with. It is a
/// program and its arguments as a list, never a line for a shell, so that nothing in it can be taken for anything but a word;
/// `catalogue::merged` checks it, and leaves one that is wrong out with the reason.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AcpAgentConfig {
    pub name: String,
    /// The program: one word, a name that is looked for or a path.
    pub command: String,
    /// What it is run with.
    pub args: Vec<String>,
    /// The names (`MY_AGENT_API_KEY`) of the variables it reads. Only names: a key is not kept in the config, and what is set
    /// in the person's own shell reaches the agent there. The catalogue shows them as what the agent needs to be signed in.
    pub env: Vec<String>,
    /// The folder it works in; the one the chat is opened in when it is not said.
    pub cwd: Option<String>,
}

/// How the window comes when the key is pressed.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SummonStyle {
    /// The window as it is, where it was.
    #[default]
    Window,
    /// A panel that slides down from the top of the screen.
    Dropdown,
}

/// The keys of the three shortcuts that work from any program: Show Cursio, Answer agents and Quick Entry. A Mac and a Linux computer have them from the start. A PC does not
/// (`KEYS_FROM_ANY_PROGRAM_AT_START`): `Ctrl+Alt` is what a keyboard with an AltGr key sends for the letter that key types (a German `@` is `Ctrl+Alt+Q`, a Polish `ć` is
/// `Ctrl+Alt+C`), and a key that the program takes for itself, before any window, would take that letter from a person who never asked for a shortcut. The switch of the
/// Shortcuts page puts the three back (`config_edit::Pick::PcKeys`), and each can be set on its own row as before.
pub const SHOW_KEY: &str = "ctrl-alt-c";
pub const ANSWER_KEY: &str = "ctrl-alt-i";
pub const QUICK_KEY: &str = "ctrl-alt-q";

/// The key that takes a picture of the window in front, of any app (`[capture]`, b2604). The capture is off until a person switches it on, so a key that a keyboard's AltGr
/// may send is taken from nobody who did not ask for it.
pub const CAPTURE_KEY: &str = "ctrl-alt-w";

/// Whether the three keys of `SHOW_KEY` are set when a file says nothing of them: on every system but Windows (b1929).
const KEYS_FROM_ANY_PROGRAM_AT_START: bool = !cfg!(windows);

/// A key of the three, as it stands when a file says nothing of it: the key, or none (empty is no key) where they are not set from the start.
fn key_at_start(key: &str) -> String {
    if KEYS_FROM_ANY_PROGRAM_AT_START { key.to_string() } else { String::new() }
}

/// The key that shows Cursio from anywhere, and hides it again.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct HotkeyConfig {
    pub enabled: bool,
    /// Modifiers and a key, joined by dashes: `ctrl-alt-w`, `cmd-shift-space`.
    pub key: String,
    /// An independent global shortcut for the Share & Talk confirmation, empty until assigned.
    pub share_and_talk: String,
    pub style: SummonStyle,
    /// How much of the screen's height the dropdown takes.
    pub height: f32,
    /// Hide when another app is used. Left out, it is on for the dropdown
    /// and off for the window.
    pub hide_on_blur: Option<bool>,
    /// Show over apps that have the whole screen. The system lets only an app
    /// without a Dock icon do that, so Cursio then lives in the menu bar alone.
    pub over_fullscreen: bool,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        HotkeyConfig {
            enabled: KEYS_FROM_ANY_PROGRAM_AT_START,
            key: SHOW_KEY.to_string(),
            share_and_talk: String::new(),
            style: SummonStyle::Window,
            height: 0.5,
            hide_on_blur: None,
            over_fullscreen: false,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct MenubarConfig {
    /// An icon in the menu bar, with a menu. While it is there, closing the
    /// window only hides it.
    pub icon: bool,
    /// The icon in the Dock. Off, Cursio is an app of the menu bar alone: no Dock icon and no place in the app switcher, while the window is away; a window that is shown has the
    /// Dock icon, because an app without one has no menu bar of its own. The icon in the menu bar is there whatever `icon` says, because it is all that is left of the app to find.
    pub dock: bool,
}

impl Default for MenubarConfig {
    fn default() -> Self {
        MenubarConfig { icon: true, dock: true }
    }
}

impl MenubarConfig {
    /// The word of the row `Show app icon` that the two keys come to. A file that takes the Dock icon away is `MenuBarOnly` whatever it says of the other key, since
    /// the app is found by that icon alone.
    pub fn app_icon(&self) -> ShowAppIcon {
        match (self.dock, self.icon) {
            (false, _) => ShowAppIcon::MenuBarOnly,
            (true, true) => ShowAppIcon::DockAndMenuBar,
            (true, false) => ShowAppIcon::DockOnly,
        }
    }
}

/// Where Cursio's icon is: the row `Show app icon` of Settings, General. It is not a key of its own: it is what `[menubar] icon` and `[menubar] dock` say together
/// (`MenubarConfig::app_icon`), so that a file that only knows `icon` reads as it always did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShowAppIcon {
    /// The Dock and the menu bar: how Cursio has always been.
    #[default]
    DockAndMenuBar,
    /// The Dock alone: the icon in the menu bar is taken away.
    DockOnly,
    /// The menu bar alone: the app has no Dock icon (the system's `Accessory` kind of app).
    MenuBarOnly,
}

impl ShowAppIcon {
    /// The word that the dump of the settings (`describe`) and the scripts have for it: the name of the control that picks it, without the row's.
    pub fn word(self) -> &'static str {
        match self {
            ShowAppIcon::DockAndMenuBar => "dock-and-menu-bar",
            ShowAppIcon::DockOnly => "dock-only",
            ShowAppIcon::MenuBarOnly => "menu-bar-only",
        }
    }

    /// What the two keys of `[menubar]` are set to for it, as `(icon, dock)`. `MenuBarOnly` keeps the icon on, so that the file never says that Cursio has no icon at all.
    pub fn keys(self) -> (bool, bool) {
        match self {
            ShowAppIcon::DockAndMenuBar => (true, true),
            ShowAppIcon::DockOnly => (false, true),
            ShowAppIcon::MenuBarOnly => (true, false),
        }
    }
}

/// What a plain click on Cursio's icon in the menu bar opens. (A click with Option held shows or hides the window, and a right
/// click, or Control and a click, is always the menu.)
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MenubarClick {
    /// The quick-entry bar, as the icon of Claude opens its own: the menu comes with the right click.
    #[default]
    Bar,
    /// The menu, as it was before the bar: both clicks open it, and the bar is a shortcut or a row of the menu away.
    Menu,
}

/// The quick-entry bar: a field over every window that sends words to an agent without Cursio coming forward.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct QuickEntryConfig {
    /// A key that opens the bar from anywhere (and closes it again): modifiers and a key joined by dashes, as for the window.
    /// Empty is no key: the icon in the menu bar and the palette open it.
    pub key: String,
}

impl Default for QuickEntryConfig {
    fn default() -> Self {
        QuickEntryConfig { key: key_at_start(QUICK_KEY) }
    }
}

/// Which display the quick terminal opens on (`[quick_terminal] display`).
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum QuickDisplay {
    /// The display the mouse pointer is on.
    #[default]
    Mouse,
    /// The display the window of the app in front is on (the one that holds most of it).
    Window,
    /// The display that has the menu bar.
    MenuBar,
}

impl QuickDisplay {
    pub const ALL: [QuickDisplay; 3] = [QuickDisplay::Mouse, QuickDisplay::Window, QuickDisplay::MenuBar];

    /// The word the file has for it, which the Settings write and `display` reads back.
    pub fn word(self) -> &'static str {
        match self {
            QuickDisplay::Mouse => "mouse",
            QuickDisplay::Window => "window",
            QuickDisplay::MenuBar => "menubar",
        }
    }
}

/// Where the quick terminal sits on its display (`[quick_terminal] edge`): in the middle, or against one of the four edges.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum QuickEdge {
    /// In the middle of the display, away from every edge.
    #[default]
    Off,
    Top,
    Left,
    Right,
    Bottom,
}

impl QuickEdge {
    pub const ALL: [QuickEdge; 5] = [QuickEdge::Off, QuickEdge::Top, QuickEdge::Left, QuickEdge::Right, QuickEdge::Bottom];

    /// The word the file has for it, which the Settings write and `edge` reads back.
    pub fn word(self) -> &'static str {
        match self {
            QuickEdge::Off => "off",
            QuickEdge::Top => "top",
            QuickEdge::Left => "left",
            QuickEdge::Right => "right",
            QuickEdge::Bottom => "bottom",
        }
    }
}

/// The least and the most of a display's width or height that the quick terminal may take, in percent (`QuickTerminalConfig::width`, `height`): a number outside them is held to them
/// wherever it comes from, the file, a row of Settings or a drag.
pub const QUICK_SHARE_LEAST: u32 = 20;
pub const QUICK_SHARE_MOST: u32 = 100;

/// The quick terminal: ONE terminal in a panel that floats over whatever app is in front, with a key of its own (`quick_terminal.rs`). It is not the window's key (`[hotkey]`),
/// which shows the whole window and is not touched by this.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct QuickTerminalConfig {
    /// Off until a person turns it on: a terminal that comes over every app is not a thing to surprise anyone with.
    pub enabled: bool,
    /// The key that shows it and puts it away: modifiers and a key joined by dashes, as for the window. Empty (as it starts) is no key: the palette's line works without one.
    pub key: String,
    pub display: QuickDisplay,
    pub edge: QuickEdge,
    /// How much of the display's width and height it takes, in percent, held between 20 and 100 whatever the file says. Left out, each is what the edge starts with
    /// (`quick_terminal::starting_shares`).
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Put away when another window is clicked, and the focus given back to the app that was in front.
    pub hide_on_blur: bool,
    /// Left out of screen sharing, recordings and screenshots while it is up. Off: a person who records the screen is not surprised by a panel that is not there.
    pub hide_during_sharing: bool,
}

impl Default for QuickTerminalConfig {
    fn default() -> Self {
        QuickTerminalConfig {
            enabled: false,
            key: String::new(),
            display: QuickDisplay::default(),
            edge: QuickEdge::default(),
            width: None,
            height: None,
            hide_on_blur: true,
            hide_during_sharing: false,
        }
    }
}

/// When Cursio speaks up through the system, while you are somewhere else.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct NotificationConfig {
    pub enabled: bool,
    /// A program rang the bell.
    pub bell: bool,
    /// A program asked for a notification itself (escape sequences 9 and 777,
    /// which coding agents use).
    pub programs: bool,
    /// A command that ran for at least this many seconds has finished.
    /// Zero turns it off.
    pub finished_after: u64,
    /// A coding agent that was busy has been quiet for this many seconds:
    /// it is done, or waiting for you. Zero turns it off.
    pub agent_idle: u64,
    /// The banner of an agent that waits has buttons: `Open`, and `Allow` and `Deny` where its ask is a short permission
    /// (`notify::Actions`). Off, every banner is told as it was before there were buttons.
    pub banner_buttons: bool,
    /// A Thread that stopped because its agent's limit was reached is told of when the limit resets (`workspace::limit_resume`): one
    /// banner at the reset, with `Continue` and `Open`. Off, nothing is kept of such a stop and no banner of the kind is told.
    pub limit_reset: bool,
    /// The tone of the Sound cells stays quiet while a Focus of the Mac (Do Not Disturb, Work, Sleep, the person's own) is on, as the banners of
    /// the system do (`notify::Notifier::tone`). The Mac asks once whether Cursio may see that a Focus is on (`macos::focus_is_on`); where the
    /// answer is no, or where the system has no such Focus, the tone plays as it did. Off, it plays in a Focus too.
    pub focus_mute: bool,
    // The grid of the page (`config::grid`): one switch for each state of an agent and each way of being told, named `STATE_WAY`.
    // `enabled` is the master of the banner cells and `dock_badge` of the badge cells; what each cell is when the file is silent is
    // `grid::default_of`, which is what Cursio did before the grid, except for the Error and the Done Badge cells: those two are what
    // `dock_badge_counts` makes them (`DockCounts::ended_too`), and a cell that the file says wins over that key.
    pub working_mark: bool,
    pub working_banner: bool,
    pub working_badge: bool,
    pub working_sound: bool,
    pub needs_mark: bool,
    pub needs_banner: bool,
    pub needs_badge: bool,
    pub needs_sound: bool,
    pub error_mark: bool,
    pub error_banner: bool,
    /// Said or not said: a file that does not say it has what `dock_badge_counts` makes it (`grid::NotificationConfig::cell`).
    pub error_badge: Option<bool>,
    pub error_sound: bool,
    pub done_mark: bool,
    pub done_banner: bool,
    /// Said or not said, as `error_badge` is.
    pub done_badge: Option<bool>,
    pub done_sound: bool,
    /// How loud the tones of the Sound cells are (`quiet`, `normal` or `loud`). Not a cell of the grid and not a key that a project may say: one volume for the window.
    pub sound_volume: SoundVolume,
    /// Which sound each state plays when its Sound cell is on (b3507): one of eight words, and the one the state always had where the file says none. Not cells of the grid
    /// and not keys that a project may say: one sound of each state for the window.
    pub working_tone: SoundTone,
    pub needs_tone: SoundTone,
    pub error_tone: SoundTone,
    pub done_tone: SoundTone,
    /// Where the line that says what the window just did stands over the panes: `bottom_center` (the foot of the middle, where it always stood) or another of the six places
    /// (`NoticePosition`). Not a key that a project may say: one place for the window.
    pub position: NoticePosition,
}

impl Default for NotificationConfig {
    fn default() -> Self {
        use grid::{default_of, State, Way};
        NotificationConfig {
            enabled: true,
            bell: true,
            programs: true,
            finished_after: 10,
            agent_idle: 10,
            banner_buttons: true,
            limit_reset: true,
            focus_mute: true,
            working_mark: default_of(State::Working, Way::Mark),
            working_banner: default_of(State::Working, Way::Banner),
            working_badge: default_of(State::Working, Way::Badge),
            working_sound: default_of(State::Working, Way::Sound),
            needs_mark: default_of(State::Needs, Way::Mark),
            needs_banner: default_of(State::Needs, Way::Banner),
            needs_badge: default_of(State::Needs, Way::Badge),
            needs_sound: default_of(State::Needs, Way::Sound),
            error_mark: default_of(State::Error, Way::Mark),
            error_banner: default_of(State::Error, Way::Banner),
            error_badge: None,
            error_sound: default_of(State::Error, Way::Sound),
            done_mark: default_of(State::Done, Way::Mark),
            done_banner: default_of(State::Done, Way::Banner),
            done_badge: None,
            done_sound: default_of(State::Done, Way::Sound),
            sound_volume: SoundVolume::Normal,
            working_tone: SoundTone::default_of(State::Working),
            needs_tone: SoundTone::default_of(State::Needs),
            error_tone: SoundTone::default_of(State::Error),
            done_tone: SoundTone::default_of(State::Done),
            position: NoticePosition::BottomCenter,
        }
    }
}

/// Where the line that says what the window just did stands, as `notifications.position` says it (b3506; Rex Beta lets a person choose where the notices of its window appear):
/// one of the six places of the panes' edge, top or bottom and left, middle or right. The line is always over the panes, clear of the tab list and of the strip, and the foot of
/// the middle is the place it had before there was a choice.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NoticePosition {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    #[default]
    BottomCenter,
    BottomRight,
}

impl NoticePosition {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            NoticePosition::TopLeft => "top_left",
            NoticePosition::TopCenter => "top_center",
            NoticePosition::TopRight => "top_right",
            NoticePosition::BottomLeft => "bottom_left",
            NoticePosition::BottomCenter => "bottom_center",
            NoticePosition::BottomRight => "bottom_right",
        }
    }

    /// Whether the line stands at the top of the panes; it stands at the foot where it does not.
    pub fn at_top(self) -> bool {
        matches!(self, NoticePosition::TopLeft | NoticePosition::TopCenter | NoticePosition::TopRight)
    }

    /// Whether the line stands at the left edge of the panes.
    pub fn at_left(self) -> bool {
        matches!(self, NoticePosition::TopLeft | NoticePosition::BottomLeft)
    }

    /// Whether the line stands at the right edge of the panes; it is in the middle where it is neither this nor `at_left`.
    pub fn at_right(self) -> bool {
        matches!(self, NoticePosition::TopRight | NoticePosition::BottomRight)
    }
}

/// How loud Cursio's own sounds are, as `notifications.sound_volume` says it (b2025; Rex has a volume for its own signals): the four tones of the Sound column
/// of Settings, Notifications are made one step quieter, as they always were, or one step louder. It is the tone's own gain (`notify::tone`); the system's volume
/// and its mute still rule the sound after it, and a tone that is switched off in the grid stays off at every volume.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum SoundVolume {
    Quiet,
    #[default]
    Normal,
    Loud,
}

impl SoundVolume {
    /// The three, quietest first. Only what keeps one tone for each of them (`notify::tone::kept`, for Windows) and the tests walk the list: the row of
    /// Settings names its three segments itself, so a Mac's build has no use for it, and clippy refuses a constant that nothing there reads.
    #[cfg(any(windows, any(test, test_support)))]
    pub const ALL: [SoundVolume; 3] = [SoundVolume::Quiet, SoundVolume::Normal, SoundVolume::Loud];

    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            SoundVolume::Quiet => "quiet",
            SoundVolume::Normal => "normal",
            SoundVolume::Loud => "loud",
        }
    }

    /// How many times the tone's peak a tone of this volume has: half (6 decibels under), the peak the tones always had, and twice it (6 over; it is still
    /// two fifths of the most a sound can be, which never clips).
    pub fn gain(self) -> f32 {
        match self {
            SoundVolume::Quiet => 0.5,
            SoundVolume::Normal => 1.0,
            SoundVolume::Loud => 2.0,
        }
    }
}

/// Which of Cursio's own sounds a state of the notification grid plays when its Sound cell is on, as `notifications.working_tone` and the three like it say it (b3507; Rex Beta
/// lets a person choose a sound for each of its states from a list, with a button that plays it). The first four are the tones that the states always had (a tick for work that
/// begins, a rise for what asks, a fall for an error, a bell for what is done) and the other four are more to pick from. `notify::tone` makes each of them, and the volume above
/// rules all of them.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SoundTone {
    Tick,
    Rise,
    Fall,
    Bell,
    Chime,
    Drop,
    Knock,
    Trill,
}

impl SoundTone {
    /// The eight, in the order that the list of Settings shows them: the four that the states had, then the four more. Only what keeps one sound for each of them
    /// (`notify::tone::kept`, for Windows), the list of Settings and the tests walk it, so a build with no window has no use for it.
    pub const ALL: [SoundTone; 8] = [
        SoundTone::Tick,
        SoundTone::Rise,
        SoundTone::Fall,
        SoundTone::Bell,
        SoundTone::Chime,
        SoundTone::Drop,
        SoundTone::Knock,
        SoundTone::Trill,
    ];

    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            SoundTone::Tick => "tick",
            SoundTone::Rise => "rise",
            SoundTone::Fall => "fall",
            SoundTone::Bell => "bell",
            SoundTone::Chime => "chime",
            SoundTone::Drop => "drop",
            SoundTone::Knock => "knock",
            SoundTone::Trill => "trill",
        }
    }

    /// What a state plays where the file says none: the sound that it always had.
    pub fn default_of(state: grid::State) -> SoundTone {
        match state {
            grid::State::Working => SoundTone::Tick,
            grid::State::Needs => SoundTone::Rise,
            grid::State::Error => SoundTone::Fall,
            grid::State::Done => SoundTone::Bell,
        }
    }
}

/// How the dictation key works.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum VoiceMode {
    /// Hold the key while talking. A tap starts listening without the key
    /// held: it goes on until you pause, or press the key again.
    #[default]
    Hold,
    /// Press to start, press to stop.
    Toggle,
    /// A short tap toggles recording. A longer press records until release.
    Auto,
}

/// How a spoken conversation begins from the wave button of a Thread. Hands-free listens as soon as the person presses Start and again after each reply, and sends after a short pause; hold to
/// talk opens the microphone only while the key or the button of the strip is held. The last way that the person chose (the menu of the wave, the gear of the strip) is kept, so that the next
/// conversation begins the same way. Nothing listens because of it: a conversation begins on a press, and a window that is opened or restored begins none.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CallMode {
    #[default]
    HandsFree,
    Hold,
}

impl CallMode {
    /// The word the file has for it: what the choice writes and `call_mode` reads back.
    pub fn word(self) -> &'static str {
        match self {
            CallMode::HandsFree => "hands-free",
            CallMode::Hold => "hold",
        }
    }

    /// The way of a conversation that was begun hands-free or not.
    pub fn of(hands_free: bool) -> CallMode {
        if hands_free { CallMode::HandsFree } else { CallMode::Hold }
    }

    pub fn is_hands_free(self) -> bool {
        self == CallMode::HandsFree
    }
}

/// How fast the Mac's voice reads a reply aloud.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SpeechRate {
    Slow,
    /// The system's own pace, which is what a voice is given when nothing is asked of it.
    #[default]
    Normal,
    Fast,
}

impl SpeechRate {
    /// The word the file has for it: what the choice of Settings writes and `speech_rate` reads back.
    pub fn word(self) -> &'static str {
        match self {
            SpeechRate::Slow => "slow",
            SpeechRate::Normal => "normal",
            SpeechRate::Fast => "fast",
        }
    }
}

pub mod voice_provider;

/// Which recognizer turns what is said into words: the system's own (what everyone has until they choose otherwise), or the one that runs on this computer, which Settings offers only
/// where a result shows it is worth having (`speech::local`).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum VoiceRecognizer {
    #[default]
    System,
    Local,
}

impl VoiceRecognizer {
    /// The word the file has for it: what the choice of Settings writes and `recognizer` reads back.
    pub fn word(self) -> &'static str {
        match self {
            VoiceRecognizer::System => "system",
            VoiceRecognizer::Local => "local",
        }
    }
}

/// Dictation: the words you say are typed into the pane you are in.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct VoiceConfig {
    /// An optional local chat-completions server for spoken questions. Both fields are required.
    /// It receives the spoken question and the previous spoken exchange with that model only.
    pub conversation_port: u16,
    /// Optional loopback planner for a controlled window. Never inferred from the conversation endpoint.
    pub window_model: String,
    pub window_port: u16,
    /// Separate, opt-in loopback endpoint for spoken questions on the Mac.
    pub realtime_port: u16,
    pub realtime_model: String,
    pub realtime_voice: String,
    /// Explicit choice for synthesized call replies on macOS and Windows, independent of Realtime.
    pub speech_service_enabled: bool,
    pub speech_service_port: u16,
    pub speech_service_model: String,
    pub speech_service_voice: String,
    pub conversation_model: String,
    pub enabled: bool,
    /// Modifiers and a key, joined by dashes, as for the window.
    pub key: String,
    pub mode: VoiceMode,
    /// A language such as `en-US` or `ru-RU`. Left out, it is the system's. `auto` goes by the keyboard in use (`voice::language_for`): Cyrillic letters are heard as Russian, any other
    /// keyboard leaves it to the system's.
    pub language: String,
    /// Press Return after the words, which sends them.
    pub send: bool,
    /// Recognize on this Mac, when the language is installed for it, and
    /// not through Apple's servers.
    pub on_device: bool,
    /// Words that, said last, press Return in place of being typed (`dictation::typing`); none by default, so that only `send` presses it.
    pub send_words: Vec<String>,
    /// The installed voice that reads a reply aloud when the reply is in that voice's language, by the system's own name for it. Empty leaves the choice to the Mac, which takes the best voice
    /// of the reply's language. A spoken conversation and reading a passage aloud read it alike.
    pub speech_voice: String,
    /// Optional local synthesis of text replies in calls on Mac. Both absolute paths are required.
    pub subscription_voice: String,
    pub piper_disabled: bool,
    pub piper_binary: String,
    pub piper_model: String,
    /// How fast replies are read aloud.
    pub speech_rate: SpeechRate,
    /// How the next spoken conversation begins from the wave button: `hands-free` (the default) or `hold`. The menu of the wave and the gear of the strip write it, so that the way that was chosen
    /// last is the way that the next one begins. It never begins a conversation or opens the microphone by itself.
    pub call_mode: CallMode,
    /// The recognizer that hears the person: `system` (the default) or `local`, the one that runs on this computer. A person who chose `local` gets it, or the reason it is not there: never the
    /// system's recognizer, and never a network, in its place.
    pub recognizer: VoiceRecognizer,
    /// Explicit cloud dictation. Never inferred from a configured account.
    pub cloud_input: Option<voice_provider::CloudInput>,
    pub raw_audio: bool,
    #[serde(default)]
    pub mic_priority: Vec<String>,
    #[serde(default)]
    pub cleanup_enabled: bool,
    #[serde(default)]
    pub strip_fillers: bool,
    /// None keeps the local host, zero releases it after the last user.
    pub model_idle_seconds: Option<u32>,
    /// Keep the sound of a dictation that failed in memory for two minutes, so that it can be heard again on this computer (`dictation::keep`). Off until it is turned on: the sound is never saved,
    /// sent, put in a message or written in a log, and what hears it again is the recognizer that runs on this computer and no other. The one file is the private copy that this recognizer reads
    /// while a Retry runs, which is removed when that ends.
    pub keep_failed: bool,
}

/// The code of Russian, which `language = "auto"` hears a keyboard of Cyrillic letters in (`Layout::typing_language`): the code that the row `Language` of Dictation writes for its word `Russian`.
/// It stands here and not in the keyboard's file because that is a file of the window, whose English the tests count.
#[cfg(any(target_os = "macos", windows, any(test, test_support)))]
pub const VOICE_RUSSIAN: &str = "ru-RU";

impl Default for VoiceConfig {
    fn default() -> Self {
        VoiceConfig {
            conversation_port: 0,
            window_model: String::new(),
            window_port: 0,
            realtime_port: 0,
            speech_service_enabled: false,
            speech_service_port: 0,
            speech_service_model: String::new(),
            speech_service_voice: String::new(),
            realtime_model: String::new(),
            realtime_voice: String::new(),
            conversation_model: String::new(),
            enabled: true,
            key: "ctrl-alt-v".to_string(),
            mode: VoiceMode::Hold,
            language: String::new(),
            send: false,
            on_device: true,
            send_words: Vec::new(),
            speech_voice: String::new(),
            subscription_voice: String::new(),
            piper_disabled: false,
            piper_binary: String::new(),
            piper_model: String::new(),
            speech_rate: SpeechRate::Normal,
            call_mode: CallMode::HandsFree,
            recognizer: VoiceRecognizer::System,
            cloud_input: None,
            raw_audio: false,
            mic_priority: Vec::new(),
            cleanup_enabled: false,
            strip_fillers: false,
            model_idle_seconds: None,
            keep_failed: false,
        }
    }
}

/// When the rail is on the screen. At rest it is a thin sliver against the
/// edge with one dot on it while an agent asks or has failed; the pointer on
/// it opens it into the pill with a quiet rounded mark and a dot for every
/// agent; and an agent that finishes or asks makes a small plate come out of
/// it for a few seconds (`RailPeeks`). It does not open by itself for any of
/// them.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RailShow {
    /// While there are agents and Cursio's window is not in front: it is the
    /// way to see them from somewhere else.
    #[default]
    Auto,
    /// While there are agents, Cursio's window in front or not.
    Always,
    /// There is no rail.
    Never,
}

/// Whether the rail comes out of its rest for a few seconds when an agent finishes or asks (`rail::peek`): a small plate with the agent's tile, its
/// name and how it stands, which goes back by itself and is opened by a click.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RailPeeks {
    /// The plate comes for a few seconds, and goes back.
    #[default]
    Briefly,
    /// The rail stays as it rests: what asks is the dot on the sliver, and what finished is not told there (the tab and the card say it).
    Never,
}

impl RailPeeks {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            RailPeeks::Briefly => "briefly",
            RailPeeks::Never => "never",
        }
    }
}

/// Where the tabs are: in a strip along the top of the window, or in a list down its left side (the sidebar), where
/// every tab says how its agent is. A person's own window has the list until the file says `tabs` (`UNTIL_SAID`); the strip, which is what the enum is by itself, is what a window that
/// a script drives and a unit test have, as it always was (`persons_own_window`).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TabsLayout {
    #[default]
    Horizontal,
    Vertical,
}

impl TabsLayout {
    /// What a person's own window has until the file says `tabs`: the list down the left side, by the owner's word of 2026-11-17 (A979e: «по умолчанию … вертикальная»). A file that says
    /// `tabs = "horizontal"` keeps the strip. It is this one line, and `config::default_look_tests` pins this word and that the file's template and the reference name the same one.
    pub const UNTIL_SAID: TabsLayout = TabsLayout::Vertical;

    /// What a file that does not say `tabs` gives this window.
    fn unsaid() -> TabsLayout {
        if persons_own_window() { TabsLayout::UNTIL_SAID } else { TabsLayout::default() }
    }
}

/// How an agent is told by its mark in the tabs, the rail, the card and the chat (A681 of 2026-11-09: two looks only): `plain` is a quiet tile with its logo in the colour of the text,
/// the same for every agent, and is what a file that says nothing gets («у нас по дефолту это плейн»); `colour` is the same tile with the logo in the agent's own colours, as the original
/// has them. A mark that a person chose in the mark menu (a colour or a picture) is a disc filled with it in either look: it was chosen to be seen. The older words `brand`, `tile` and `cards`
/// are read as `colour`, the nearest look that shows the agent's colour, so a person who chose one of them keeps colour and is never moved to plain; the app never writes a word in a person's
/// file in their place. A tab of several panes is a stack of cards in both looks, up to three unless `tab_icon_count` says another number (`mark::stack`).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AgentIcons {
    #[default]
    Plain,
    #[serde(alias = "color", alias = "brand", alias = "tile", alias = "cards")]
    Colour,
}

impl AgentIcons {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            AgentIcons::Plain => "plain",
            AgentIcons::Colour => "colour",
        }
    }
}

/// How the icon of a file is drawn in the Files tree and in the Changes list (`file_icons`, `build148`): `calm` is the glyph of its kind in the
/// quiet ink of the row, as it always was; `colour` tints it by what the file is (Rust, Markdown, a lock file ...), and a folder by its name
/// when it is `src`, `docs`, `tests` or `assets` (`file_icon_colour.rs`). Only `colour` gives a row of the Changes list the glyph before its name.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FileIcons {
    #[default]
    Calm,
    #[serde(alias = "color")]
    Colour,
}

impl FileIcons {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            FileIcons::Calm => "calm",
            FileIcons::Colour => "colour",
        }
    }
}

/// When the icon of a tab shows its colour (`tab_icon_colour`, `build117` t3), where `agent_icons` says how colourful it is when it does:
/// `always` is how it was, `active_panes` is the icon of the pane that has the keyboard in the tab in front and no other, `active_tabs`
/// is every icon of the tab in front, and `never` is none. An icon that does not show its colour is the quiet tile with its picture in the
/// theme's muted ink; the `plain` look has no colour to take away, and a mark that has none of its own is left as it is.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TabIconColour {
    #[default]
    Always,
    ActivePanes,
    ActiveTabs,
    Never,
}

impl TabIconColour {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            TabIconColour::Always => "always",
            TabIconColour::ActivePanes => "active_panes",
            TabIconColour::ActiveTabs => "active_tabs",
            TabIconColour::Never => "never",
        }
    }
}

/// How a pane with no agent in it is drawn on its tab and at the head of the pane (`shell_icons`, `build117` t5): `drawn` is the picture of
/// the program in front of it (cargo, node, git, an editor ...; build101), as it was, and `plain` is the one quiet prompt of a shell for every
/// pane that has no agent. `themed` (b3173, Rex's `Use theme accent`) is the picture of `drawn` in the look's own accent, on the quiet tile of the look, where `drawn` is the grey of nobody's colour. `ink` (b3482, Rex's
/// `Use theme`, the fourth word of his `Shell icon theme`) is the same picture in the text colour of the Terminal, on the same tile. Where `tab_icon_colour` takes the colour away, both are the muted tile.
/// What an agent or a person gave to a pane is left as it is by all four. New words go at the END, so that no number of a variant moves.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ShellIcons {
    #[default]
    Drawn,
    Plain,
    Themed,
    Ink,
}

impl ShellIcons {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            ShellIcons::Drawn => "drawn",
            ShellIcons::Plain => "plain",
            ShellIcons::Themed => "themed",
            ShellIcons::Ink => "ink",
        }
    }
}

/// Which colour the picture on a tab icon is drawn in (`tab_icon_tint`, b3324; Rex Beta's tint source for the mark of a tab): `off` is what a tab icon always was (the agent's own colours, or the quiet ink of the look),
/// `accent` is the look's own accent and `terminal` the text colour of the Terminal, each moved towards the text only as far as it takes to be seen on the quiet tile (`widgets::brand_ink`). It tints the picture of the cards of
/// the tab icons (the strip, the list, the pinned chip and the overview's corner), and nothing else: the head of a pane is no tab icon, a colour or a picture that was chosen for a pane stays, and where `tab_icon_colour` takes the
/// colour away the tile is the muted one whatever this says. A program's picture that `shell_icons` gives its own colour (`themed` or `ink`) is that colour, the more particular of the two.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TabIconTint {
    #[default]
    Off,
    Accent,
    Terminal,
}

impl TabIconTint {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            TabIconTint::Off => "off",
            TabIconTint::Accent => "accent",
            TabIconTint::Terminal => "terminal",
        }
    }
}

/// How many pane icons a tab shows at the most (`tab_icon_count`, b3483; Rex Beta's `Tab Icon Count`, up to five pane icons along the top and three in a vertical tab): a whole number of cards from `1` to `5`, and
/// `3`, which a file that says nothing has, is the stack that a tab has always had. The strip, the pinned chip and the corner of an overview card have room for all five; the list of tabs at the side has room for three (the
/// mark's column is as wide as it is) and shows no more than that whatever this says. A tab of more panes than cards says `+N` for the rest. A number outside the range is read as the nearest end of it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct TabIconCount(pub i32);

impl Default for TabIconCount {
    fn default() -> TabIconCount {
        TabIconCount(3)
    }
}

impl TabIconCount {
    pub const LEAST: i32 = 1;
    /// The most that any place has room for (`mark::stack::WIDEST` is the same number, and says so at its end).
    pub const MOST: i32 = 5;

    /// The count a number of cards is: as far as the least and the most go.
    pub fn snapped(cards: i64) -> TabIconCount {
        TabIconCount(cards.clamp(i64::from(TabIconCount::LEAST), i64::from(TabIconCount::MOST)) as i32)
    }

    /// The next count up or down; the same at the end of the range.
    pub fn stepped(self, up: bool) -> TabIconCount {
        TabIconCount::snapped(i64::from(self.0) + if up { 1 } else { -1 })
    }

    /// What the stepper of the row says: the number.
    pub fn shown(self) -> String {
        self.0.to_string()
    }

    /// The number of cards, as the stack of the tabs counts them (`mark::stack::set_count`).
    pub fn cards(self) -> usize {
        TabIconCount::snapped(i64::from(self.0)).0 as usize
    }
}

/// What stands behind the Threads (`thread_background`): `glyphs` is a field of letters and digits in the
/// quietest ink, re-rolled over time, in which soft patches light and travel while the person is at the window (`chat_ui::glyph_field`), and `off` is the plain ground; the two are what the card
/// of backgrounds calls `No theme`. A scene that a plugin gives is the rest (below). A file that says nothing gets `glyphs`; a word that is none of these is a fault of the file and the key falls
/// back to `glyphs` (`Config::load`), but for `aurora`, `dots` and `dusk`: the three small pictures that the window used to draw itself are gone, and a file that still names one is read as `glyphs`
/// with no fault. A scene stays behind a Thread that has messages in it, under a stronger veil (A1145); the field of letters is the empty Thread's alone and the first message takes it away. A run
/// that does not move (reduced motion) draws the field of letters not at all and a scene as its one still picture. A project may say its own (`[projects."/folder"]`,
/// `config::project::Key::ThreadBackground`). New words go at the END, so that no number of a variant moves.
///
/// A plugin may give scenes too (b2695, data only, `[[backgrounds]]` of its `plugin.toml`): the file then says the scene's key, `plugin-id/scene-id`, which the strict reader takes as
/// it stands whether or not that plugin is there, so that turning a plugin off does not lose the person's choice. It is looked for only when the Thread is drawn
/// (`chat_ui::backdrops::of`), and a key that finds nothing draws the default and stays in the file as it was written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ThreadBackground {
    #[default]
    Glyphs,
    Off,
    /// A scene that a plugin gives, by its key (`plugin_scenes::parse_key` says what a key is).
    Scene(String),
}

impl ThreadBackground {
    /// The word the file has for it: one of the two, or the scene's key.
    pub fn word(&self) -> &str {
        match self {
            ThreadBackground::Glyphs => "glyphs",
            ThreadBackground::Off => "off",
            ThreadBackground::Scene(key) => key,
        }
    }

    /// The setting that a word of the file says: one of the two as it is spelled, or a key written as a scene's is (`plugin-id/scene-id`), whatever plugins there are. The three words of the small pictures
    /// that the window used to draw itself read as the field of letters, as a file written before they went says them. None for any other word.
    pub fn from_word(word: &str) -> Option<ThreadBackground> {
        Some(match word {
            "glyphs" => ThreadBackground::Glyphs,
            "off" => ThreadBackground::Off,
            "aurora" | "dots" | "dusk" => ThreadBackground::Glyphs,
            other => {
                crate::plugin_scenes::parse_key(other)?;
                ThreadBackground::Scene(other.to_string())
            }
        })
    }
}

impl<'de> Deserialize<'de> for ThreadBackground {
    /// One of the two words or a scene's key; any other word is a fault of that key alone (the strict reader leaves it out and the key has its default).
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let word = String::deserialize(deserializer)?;
        ThreadBackground::from_word(&word).ok_or_else(|| {
            <D::Error as serde::de::Error>::custom(format!(
                "unknown variant `{word}`, expected `glyphs`, `off` or the key of a plugin's scene (`plugin-id/scene-id`)"
            ))
        })
    }
}

/// Whether a Thread tells its agent where it runs (`client_prompt`, b1544): a short paragraph, given to Claude Code and Codex as the system prompt of
/// the session, which says that the agent is in Cursio, with other panes beside it, and which of Cursio's tools it has (`acp::system_paragraph`).
/// `on` unless the file says `off`; `off` sends none. It is read at each start of a session, so a Thread that runs keeps what it began with.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ClientPrompt {
    #[default]
    On,
    Off,
}

impl ClientPrompt {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            ClientPrompt::On => "on",
            ClientPrompt::Off => "off",
        }
    }

    /// Whether the paragraph is given.
    pub fn is_on(self) -> bool {
        self == ClientPrompt::On
    }

    /// The choice that a switch makes.
    pub fn of(on: bool) -> ClientPrompt {
        if on { ClientPrompt::On } else { ClientPrompt::Off }
    }
}

/// How big the interface is, in per cent of what it was drawn at before there was a choice: 85 to 140, in steps of 5. The
/// text of the panes has a size of its own (`font.size`) and does not follow it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct UiScale(pub u32);

impl Default for UiScale {
    fn default() -> Self {
        UiScale(UiScale::WHOLE)
    }
}

impl UiScale {
    pub const WHOLE: u32 = 100;
    pub const LEAST: u32 = 85;
    pub const MOST: u32 = 140;
    pub const STEP: u32 = 5;

    /// The step a number of per cent is nearest to, as far as the least and the most go.
    pub fn snapped(percent: i64) -> UiScale {
        let step = i64::from(UiScale::STEP);
        let nearest = (percent + step / 2).div_euclid(step) * step;
        UiScale(nearest.clamp(i64::from(UiScale::LEAST), i64::from(UiScale::MOST)) as u32)
    }

    /// The next step up or down; the same at the end of the range.
    pub fn stepped(self, up: bool) -> UiScale {
        let step = i64::from(UiScale::STEP);
        UiScale::snapped(i64::from(self.0) + if up { step } else { -step })
    }
}

/// The word in the log when a `ui_scale` of the file is not a step of the scale and is moved to the nearest one (`UiScale::snapped`), as it is for the other numbers that are
/// put right when a file is read: the number that the file has and the one that is used. Nothing for a number that is a step.
fn ui_scale_said(asked: u32, used: UiScale) -> Option<String> {
    (used.0 != asked).then(|| {
        format!("config: ui_scale {asked} is not a step of {} to {} in steps of {}; {} is used", UiScale::LEAST, UiScale::MOST, UiScale::STEP, used.0)
    })
}

/// The word in the log when a folder of `project_roots` is the root of a whole disk (`/`, `D:\`). Once its closing separator is cut it has no name left, so it is no place that the file
/// can keep, and a disk is too much to look through for projects: it is left out, and a person who put it there is told so, as Settings refuses `~` in words. Nothing for any other text.
fn whole_disk_said(typed: &str) -> Option<String> {
    let bare = typed.trim_end_matches(crate::os_paths::separators());
    (crate::os_paths::is_rooted(typed) && !crate::os_paths::is_rooted(bare) && crate::os_paths::tilde_below(bare).is_none())
        .then(|| format!("config: project_roots {typed} is a whole disk, which is too much to look through for projects; it is left out (name a folder on it, like ~/code)"))
}

/// How tight the lists of the interface are: `comfortable` (the default) or `compact`, which makes the rows of the
/// sessions, the files, the changes, the tabs of the sidebar, the palette and the settings about a sixth lower.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
}

impl Density {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            Density::Comfortable => "comfortable",
            Density::Compact => "compact",
        }
    }
}

/// What the libraries under the window say that the window's log keeps (`log_level`, b3638): none of it (`off`, the default) or what is said at that level and at the more serious ones. The levels below `info` are not
/// offered: a library says them many times a second, and the log is a file of 256 KB.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    #[default]
    Off,
    Error,
    Warn,
    Info,
}

impl LogLevel {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            LogLevel::Off => "off",
            LogLevel::Error => "error",
            LogLevel::Warn => "warn",
            LogLevel::Info => "info",
        }
    }
}

/// How tall the head of a pane is and how much room it keeps round its pieces: `comfortable` (the default, the head as it always was) or `compact`,
/// which is one step lower with narrower padding. The numbers are one table (`design::pane_head`); the text of the head and of the panes is the same
/// size in both, and the rows of the lists are the other setting's (`density`).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PaneStyle {
    #[default]
    Comfortable,
    Compact,
}

impl PaneStyle {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            PaneStyle::Comfortable => "comfortable",
            PaneStyle::Compact => "compact",
        }
    }
}

/// When the head of a pane is drawn, as `pane_head` says it (Rex Beta's `paneHeaderVisibility`): `hover` (the default, the head as it always was: clear until the pointer is on its pane,
/// and drawn at rest where its pane asks the person for something), `always` (every head whole at all times) or `hidden` (a head is drawn only where its pane asks the person for
/// something, or where `Reveal pane head` brought it). A head that is not drawn keeps its room (`workspace/pane_head_shows.rs`), except for a card at the window's top while the toolbar is away
/// (`chrome`): that card begins at the window's edge and its head lies over its first lines (`workspace/top_room.rs`).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PaneHeadShows {
    Always,
    #[default]
    Hover,
    Hidden,
}

impl PaneHeadShows {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            PaneHeadShows::Always => "always",
            PaneHeadShows::Hover => "hover",
            PaneHeadShows::Hidden => "hidden",
        }
    }
}

/// How far the words of the window stand from what is behind them, as `text_contrast` says it (b2025; T3 Code mixes the text colour towards black or white): `normal` is every
/// look as it is, with the floors that `Theme` holds its three steps of words to, and `higher` takes the main words further towards white on a dark look and towards black on a light
/// one and the quiet and the faintest words up to a higher floor (`theme::text_contrast`). It is the words of the window: the text of a pane is the terminal's own
/// (`terminal_min_contrast`), and the colours of a look stay what the look says.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum TextContrast {
    #[default]
    Normal,
    Higher,
}

impl TextContrast {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            TextContrast::Normal => "normal",
            TextContrast::Higher => "higher",
        }
    }
}

/// How a Mac draws the strokes of pale text on a dark ground, as `font_smoothing` says it (b2899, his A1023: the text of a dark look is bolder here than in Cursor): `system` is what the Mac
/// does and what every window had until now, the system's own smoothing, which draws pale text about a fifth wider than the font's stroke (a stem of 1.75 device pixels at 15 points where the font has
/// 1.45), and `antialiased` turns that off for Cursio only, so that the text has the weight of its font (17 per cent thinner in a dark look, and the same in a light one, whose dark text has no
/// widening). It is read once, when Cursio starts, and it is a Mac's: `font_smoothing::apply` is the one place that does it.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum FontSmoothing {
    #[default]
    System,
    Antialiased,
}

impl FontSmoothing {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            FontSmoothing::System => "system",
            FontSmoothing::Antialiased => "antialiased",
        }
    }
}

/// The colours that a change is drawn in, as `diff_colours` says it: `standard` is the green and the red of the look, as a line that was added and a line that was taken away always were;
/// `colour_blind` is a blue and an orange that stay two colours for a person who does not see red or green; `high_contrast` takes the marks as far from what is behind them as 7 to 1 and lays
/// a heavier fill under a changed line (`theme::diff_colours`). It is the marks of a change in the Thread, in the lists of changes and in the code of a block: nothing else of the look.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum DiffColours {
    #[default]
    Standard,
    ColourBlind,
    HighContrast,
}

impl DiffColours {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            DiffColours::Standard => "standard",
            DiffColours::ColourBlind => "colour_blind",
            DiffColours::HighContrast => "high_contrast",
        }
    }
}

/// When a swipe of two fingers across the trackpad puts the list of the vertical tabs away and brings it back, as `sidebar_swipe` says it (build118,
/// t4): never (what the window has always done), only while ⌥ is held from the first touch to the lift, or always. `WithOption` is `option` in the file:
/// the name of the key on a Mac is a word of the file, and a variant that is called Option would be read as the standard library's. A list that is hidden at the edge
/// (`tabs_hide = "auto"`) is swiped whatever the key says (`Workspace::swipe_mode`, his A980b), and Settings has no row for the key.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum SidebarSwipe {
    #[default]
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "option")]
    WithOption,
    #[serde(rename = "always")]
    Always,
}

/// Which of the two looks of the window is worn (`interface_style`, build119): `classic`, the look Cursio always had with solid panels and
/// controls, or `glass`, where the desktop shows faintly through the strip, the sidebar, the panels and the panes and the controls are
/// lighter washes on it (the numbers are one table, `glass_style.rs`). Glass is what a person's own window wears until the file says (`UNTIL_SAID`); Classic is what a window that a script
/// drives and a unit test wear (`persons_own_window`), and what a file that says `classic` or `glass = false` keeps. The key `glass` of the first
/// translucent window says the same thing as a yes or a no and is kept equal to this one (`settled`): a file with only `glass = true` is read
/// as `glass`, a file with both keys that disagree is read as the style key says.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum InterfaceStyle {
    #[default]
    Classic,
    Glass,
}

impl InterfaceStyle {
    /// The two, in the order they are shown: the one that is new first.
    pub const ALL: [InterfaceStyle; 2] = [InterfaceStyle::Glass, InterfaceStyle::Classic];

    /// What a person's own window wears until the file says `interface_style` or `glass`: Glass, by the owner's word of 2026-11-17 (A979c: «стиль интерфейса по умолчанию глас»). A file that
    /// says `interface_style = "classic"` or `glass = false` keeps Classic, and where the desktop cannot show through a window the three places that already handle that (`access::glass_shown`,
    /// the Settings row, the palette) say so and wear Classic. It is this one line, and `config::default_look_tests` pins this word and that the file's template and the reference name the same one.
    pub const UNTIL_SAID: InterfaceStyle = InterfaceStyle::Glass;

    /// What a file that says neither key gives this window.
    fn unsaid() -> InterfaceStyle {
        if persons_own_window() { InterfaceStyle::UNTIL_SAID } else { InterfaceStyle::default() }
    }

    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            InterfaceStyle::Classic => "classic",
            InterfaceStyle::Glass => "glass",
        }
    }

    /// Its name in English, which is the key of its row in the table: a place that says it to a person asks `tr!` for it, and the one line
    /// about a file whose two style keys disagree keeps it in English.
    pub fn name(self) -> &'static str {
        match self {
            InterfaceStyle::Classic => "Classic",
            InterfaceStyle::Glass => "Glass",
        }
    }

    /// The style a word of the file names: exactly the two words, as the reader takes them. None for any other.
    pub fn from_word(word: &str) -> Option<InterfaceStyle> {
        InterfaceStyle::ALL.into_iter().find(|style| style.word() == word)
    }

    /// The style the old key `glass` says.
    pub fn of_glass(glass: bool) -> InterfaceStyle {
        if glass { InterfaceStyle::Glass } else { InterfaceStyle::Classic }
    }

    /// Whether it is the style the old key `glass` calls on.
    pub fn is_glass(self) -> bool {
        self == InterfaceStyle::Glass
    }
}

/// The style a file means, from the two keys that can name it, and the one line that says so when they disagree. The style key wins: it is
/// the newer word and the one the window writes (with `glass` beside it, equal). With neither the style is what this window has until the file says (`InterfaceStyle::unsaid`: Glass in a
/// person's own window, Classic in a window that a script drives and in a unit test); with only `glass` it is what `glass` says. A style word that is none of the two is no style (the
/// lenient reader left it out and said so), so `glass` decides.
fn choose_style(style: Option<InterfaceStyle>, glass: Option<bool>) -> (InterfaceStyle, Option<String>) {
    match (style, glass) {
        (Some(style), Some(glass)) if InterfaceStyle::of_glass(glass) != style => (
            style,
            Some(format!(
                "config: interface_style = \"{}\" and glass = {glass} disagree; interface_style is used, so the window is {}",
                style.word(),
                style.name()
            )),
        ),
        (Some(style), _) => (style, None),
        (None, Some(glass)) => (InterfaceStyle::of_glass(glass), None),
        (None, None) => (InterfaceStyle::unsaid(), None),
    }
}

/// What the text of a file says of the two keys, read from the file itself and not from the two fields: whether a key was there is
/// what the choice is made on (`choose_style`), and a field that serde left at its default cannot say that.
fn style_in(text: &str) -> (InterfaceStyle, Option<String>) {
    let table = text.parse::<toml::Table>().unwrap_or_default();
    let style = table.get("interface_style").and_then(toml::Value::as_str).and_then(InterfaceStyle::from_word);
    let glass = table.get("glass").and_then(toml::Value::as_bool);
    choose_style(style, glass)
}

/// How much of the desktop shows through the Glass (`glass_amount`): a whole number of steps from `-4` to `4`, and `0`, which a file that says nothing has, is the Glass as it always was.
/// A step up lets more of the desktop through, as far as the clear glass (`glass_style::Strength::Clear`) at `4`; a step down lets less through, so that `-4` is as far under the
/// calm glass as `4` is over it. The numbers of the glass are one table (`glass_style.rs`); this is how far along it the window goes. A number outside the range is read as the
/// nearest end of it.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct GlassAmount(pub i32);

impl GlassAmount {
    pub const LEAST: i32 = -4;
    pub const MOST: i32 = 4;

    /// The amount a number of steps is: as far as the least and the most go.
    pub fn snapped(steps: i64) -> GlassAmount {
        GlassAmount(steps.clamp(i64::from(GlassAmount::LEAST), i64::from(GlassAmount::MOST)) as i32)
    }

    /// The next step up or down; the same at the end of the range.
    pub fn stepped(self, up: bool) -> GlassAmount {
        GlassAmount::snapped(i64::from(self.0) + if up { 1 } else { -1 })
    }

    /// What the stepper of the row says: `0` for the glass as it was, and the steps with their sign otherwise.
    pub fn shown(self) -> String {
        if self.0 == 0 { "0".to_string() } else { format!("{:+}", self.0) }
    }
}

/// Whether the tabs hide themselves until the pointer is at their edge of the window, as `tabs_hide` says it (build124, t2): `never` is what the
/// window has always done (the tabs are drawn where they stand), `auto` takes them out of the layout and brings them back while the pointer is at
/// the edge where they stand or a key asks for them. With the list of the vertical tabs the list is laid over the panes as a drawer at the left
/// or the right edge (`workspace/sidebar_hide.rs`); with the strip of the horizontal tabs the WHOLE bar goes with it and comes back at the top, in its row, or
/// at the bottom, over the panes (`workspace/strip_hide.rs`). It never changes `tabs`: a person who turns it off finds the tabs where they were. `hidden` is the third
/// word: the tabs are hidden as with `auto`, but the pointer at their edge brings nothing; only a hand does: a command, F6 for the list or a swipe (`workspace/tabs_hidden.rs`).
/// The palette's `Reveal the tabs` is a peek: the tabs are up for `sidebar::hide::PEEK` (about three seconds) and go by themselves, unless the pointer has come into them (b3171).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TabsHide {
    #[default]
    Never,
    Auto,
    Hidden,
}

impl TabsHide {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            TabsHide::Never => "never",
            TabsHide::Auto => "auto",
            TabsHide::Hidden => "hidden",
        }
    }

    /// Whether the tabs leave the layout and come back only when asked for: with `auto` and with `hidden`.
    pub fn hides(self) -> bool {
        self != TabsHide::Never
    }

    /// What the strip of tabs along the top or the foot does when the window's top row (`chrome`) says its word too: the strip is part of that row, so it is away if either says so, and it waits
    /// for a hand if either says `hidden`.
    pub fn with_row(self, row: ChromeShows) -> TabsHide {
        match (self, row.strip_word()) {
            (TabsHide::Hidden, _) | (_, TabsHide::Hidden) => TabsHide::Hidden,
            (TabsHide::Auto, _) | (_, TabsHide::Auto) => TabsHide::Auto,
            _ => TabsHide::Never,
        }
    }
}

/// Which side of the window the list of the vertical tabs stands on, as `tabs_side` says it (build187, b673): `left` is what the window has always
/// done, `right` mirrors the list, its drawer, its swipe and its resize edge to the right edge of the window, and the traffic lights stay at the
/// left with the bar. It is read with `tabs = "vertical"` and ignored with the tabs along the top, and it never changes `tabs`: a person who
/// turns it back finds the list where it was. With `right` the Files and Changes panel stands at the LEFT of the panes, so that each edge of the window has one sidebar (build314,
/// `tabs_side::FilesAt`). (The name is not `Side`: that is the panels' own, Sessions at the left and Files and Changes at the right.)
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum TabsSide {
    #[default]
    Left,
    Right,
}

impl TabsSide {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            TabsSide::Left => "left",
            TabsSide::Right => "right",
        }
    }

    /// The other side, which the palette's one command goes to.
    pub fn other(self) -> Self {
        match self {
            TabsSide::Left => TabsSide::Right,
            TabsSide::Right => TabsSide::Left,
        }
    }
}

/// Which edge of the window the bar of the horizontal tabs stands at, as `strip_at` says it (the owner's A1039f, and his A1163a: the WHOLE bar goes, not the strip alone): `top` is what the window
/// has always done (the strip is in the bar's row, beside the traffic lights), `bottom` makes the whole bar, with its tabs, the project and the buttons, the last row of the window, under the panes, and
/// leaves the top with the room of the traffic lights and nothing else. It is read with `tabs = "horizontal"` and ignored with the list of the vertical tabs (as `tabs_side` is read with the list), and
/// it never changes `tabs`: a person who turns it back finds the bar where it was. A window of Windows keeps its bar along the top whatever the key says: the bar is its caption.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum StripAt {
    #[default]
    Top,
    Bottom,
}

impl StripAt {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            StripAt::Top => "top",
            StripAt::Bottom => "bottom",
        }
    }

    /// The other edge, which the palette's one command goes to.
    pub fn other(self) -> Self {
        match self {
            StripAt::Top => StripAt::Bottom,
            StripAt::Bottom => StripAt::Top,
        }
    }
}

/// The corner of the panes that the strip of the floating windows that are put away stands in, as `put_away_at` says it (b4149): ONE corner for the strip of every tab. `bottom_left` is
/// where the strip has always stood, along the foot at the left, so nothing is different until the file says another word or a chip is let go over another quarter of the panes. A strip
/// at a corner at the top stands under the heads of the panes.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum PutAwayAt {
    #[default]
    BottomLeft,
    TopLeft,
    TopRight,
    BottomRight,
}

impl PutAwayAt {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            PutAwayAt::BottomLeft => "bottom_left",
            PutAwayAt::TopLeft => "top_left",
            PutAwayAt::TopRight => "top_right",
            PutAwayAt::BottomRight => "bottom_right",
        }
    }
}

/// Where the tabs stand, as the ONE choice of Settings says it: four words for what two layouts and their two edges write (`tabs` with `strip_at` for the strip,
/// `tabs` with `tabs_side` for the list). `Top` and `Bottom` are the strip, `Left` and `Right` the list. Choosing a place writes `tabs` and the key of that layout's
/// edge and nothing else (`config_edit::Pick::TabsPlace`): the other layout's edge, and `tabs_hide`, stay as the file has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TabsPlace {
    Top,
    Bottom,
    Left,
    Right,
}

impl TabsPlace {
    /// Every place, in the order the choice lists them: the tests that walk each place take it from here, the row of Settings spells its four words out.
    #[cfg(any(test, test_support))]
    pub const ALL: [TabsPlace; 4] = [TabsPlace::Top, TabsPlace::Bottom, TabsPlace::Left, TabsPlace::Right];

    /// The place a config puts the tabs at now.
    pub fn of(config: &Config) -> Self {
        match (config.tabs, config.strip_at, config.tabs_side) {
            (TabsLayout::Horizontal, StripAt::Top, _) => TabsPlace::Top,
            (TabsLayout::Horizontal, StripAt::Bottom, _) => TabsPlace::Bottom,
            (TabsLayout::Vertical, _, TabsSide::Left) => TabsPlace::Left,
            (TabsLayout::Vertical, _, TabsSide::Right) => TabsPlace::Right,
        }
    }

    /// The layout of the tabs this place is.
    pub fn layout(self) -> TabsLayout {
        match self {
            TabsPlace::Top | TabsPlace::Bottom => TabsLayout::Horizontal,
            TabsPlace::Left | TabsPlace::Right => TabsLayout::Vertical,
        }
    }
}

/// What a tab says of how its agent stands, the one choice of the two keys that said it: the mark (`tab_status`, the dot and the turning dots) and the words (`tab_words`, the capsule after the title).
/// The four are every way the two keys can stand, so the choice shows what the file says whatever it says. A press writes both keys (`config_edit::Pick::TabSays`), so a file never leaves
/// one of them to a default that moves with the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabSays {
    Nothing,
    Mark,
    Words,
    Both,
}

impl TabSays {
    /// What a config says now.
    pub fn of(config: &Config) -> Self {
        match (config.tab_status, config.tab_words()) {
            (false, false) => TabSays::Nothing,
            (true, false) => TabSays::Mark,
            (false, true) => TabSays::Words,
            (true, true) => TabSays::Both,
        }
    }

    /// Whether the mark of how the agent stands is drawn.
    pub fn mark(self) -> bool {
        matches!(self, TabSays::Mark | TabSays::Both)
    }

    /// Whether the capsule of words is drawn.
    pub fn words(self) -> bool {
        matches!(self, TabSays::Words | TabSays::Both)
    }
}

/// Which language the window's words are in, as `language` says it (build292, the owner's A846 (5)): `en` is English, which a file that says nothing of it gets, `ru` is Russian, and
/// `auto` follows the system's list of languages (the first one the window has words for, English when it has none). It is read once, when Cursio starts, so a change is seen the next
/// time it opens (`i18n.rs`). A test and a Cursio with no window are English whatever the file says, and so is a scripted run with `auto`. A person is never shown Russian for having
/// a Mac that speaks it (his A1062: `auto` was the default, and the lines of a table that is not finished came out in Russian inside an English window): the language is asked for. (What dictation listens
/// in is `[voice] language`, which is another key.)
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Auto,
    #[default]
    En,
    Ru,
}

impl Language {
    /// The word the file has for it: what the choice of Settings writes and `language` reads back.
    pub fn word(self) -> &'static str {
        match self {
            Language::Auto => "auto",
            Language::En => "en",
            Language::Ru => "ru",
        }
    }
}

/// What the file chooses for the window's words, read at once and by itself: the words are asked for before anything holds a config. The notes of a file
/// that has something left out are the window's to tell, when it loads its own copy; none is told here.
pub fn language_chosen() -> Language {
    Config::load().0.language
}

/// Whether the window being made is a person's own, which is the one question that every key with a word that is new asks (`TabsLayout::UNTIL_SAID`, `InterfaceStyle::UNTIL_SAID`,
/// `ChromeShows::UNTIL_SAID`, `EyeGroup::UNTIL_SAID`, `EACH_PROCESS_UNTIL_SAID`): a key that the file does not have takes the new word in a person's own window, and keeps the old one in a window that a script drives and in a unit
/// test, so that no old script, picture or pin moves. It is the rule of the set of buttons (`chrome_buttons::calm_window`), which `CURSIO_CHROME=calm` bends for a script, and a test that
/// must see what a person's own window gets holds an `OwnWindow` for its length instead (the environment is the whole process's, and tests run side by side).
pub fn persons_own_window() -> bool {
    #[cfg(any(test, test_support))]
    {
        if let Some(own) = WINDOW_OF_THE_TEST.with(std::cell::Cell::get) {
            return own;
        }
    }
    crate::chrome_buttons::calm_window()
}

#[cfg(any(test, test_support))]
thread_local! {
    /// What the test of this thread says the window is: nothing unless an `OwnWindow` is held.
    static WINDOW_OF_THE_TEST: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// A test's way to be a person's own window (`now`) or a window that a script drives (`scripted`, whatever `CURSIO_CHROME` says): what a key that the file does not have gives is what it
/// gives there while this is held, on this thread. The answer before is put back when it is dropped, a failed assert too.
#[cfg(any(test, test_support))]
pub struct OwnWindow(Option<bool>);

#[cfg(any(test, test_support))]
impl OwnWindow {
    pub fn now() -> OwnWindow {
        OwnWindow(WINDOW_OF_THE_TEST.with(|cell| cell.replace(Some(true))))
    }

    pub fn scripted() -> OwnWindow {
        OwnWindow(WINDOW_OF_THE_TEST.with(|cell| cell.replace(Some(false))))
    }
}

#[cfg(any(test, test_support))]
impl Drop for OwnWindow {
    fn drop(&mut self) {
        WINDOW_OF_THE_TEST.with(|cell| cell.set(self.0));
    }
}

/// The words of the older key `chrome_when_list_away` (design40, the owner's A759), which is only READ now: a file that has it and no `chrome` of its own keeps what it chose
/// (`ChromeShows::of_old`). Nothing writes it any more; the window's top row and its three words are `ChromeShows`.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum ChromeWhenListAway {
    #[default]
    Always,
    Hover,
}

/// What the window's top row does, as `chrome` says it: the traffic lights, the window's buttons and, where the tabs stand along the top or the foot, the strip, in every layout of the
/// window (Rex Beta's three words for its toolbar: `Always show`, `Show on hover`, `Hidden`). `always` draws the row all the time, and it takes its room. `hover` draws none of it at rest and gives
/// its room to the panes and the list, which begin at the window's top edge with the window's own margin; it comes OVER them, without moving anything, while the pointer is in the row along the
/// top, and goes when the pointer has left it. `hidden` is `hover` with the pointer taken out of it: the row comes only when a hand asks (`Reveal toolbar` in the palette), for a few seconds.
/// The older key `chrome_when_list_away` is still read for a file that has no `chrome` of its own: its `always` is `always` and its `hover` is `hover`.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum ChromeShows {
    #[default]
    Always,
    Hover,
    Hidden,
}

impl ChromeShows {
    /// What a person's own window does until the file says a word: the row comes under the pointer, as Rex's does. A window that a script drives and a unit test keep `always`
    /// (`Config::chrome_shows`), so that no old script, picture or pin moves.
    pub const UNTIL_SAID: ChromeShows = ChromeShows::Hover;

    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            ChromeShows::Always => "always",
            ChromeShows::Hover => "hover",
            ChromeShows::Hidden => "hidden",
        }
    }

    /// Whether the row is away at rest: everything but `always`.
    pub fn conceals(self) -> bool {
        self != ChromeShows::Always
    }

    /// Whether the pointer at the top brings the row: `hover` only. With `hidden` the row waits for a hand.
    pub fn pointer_brings(self) -> bool {
        self == ChromeShows::Hover
    }

    /// What the older key says in the new key's words.
    pub fn of_old(old: ChromeWhenListAway) -> ChromeShows {
        match old {
            ChromeWhenListAway::Always => ChromeShows::Always,
            ChromeWhenListAway::Hover => ChromeShows::Hover,
        }
    }

    /// The word of `tabs_hide` that the strip of tabs along the top or the foot hides by when this says so: the strip is part of the row, so the row that is away takes it away, and `hidden` takes the
    /// pointer out of it as `tabs_hide = "hidden"` does.
    pub fn strip_word(self) -> TabsHide {
        match self {
            ChromeShows::Always => TabsHide::Never,
            ChromeShows::Hover => TabsHide::Auto,
            ChromeShows::Hidden => TabsHide::Hidden,
        }
    }
}

/// Whether a tab of the list of what goes on with more than one busy pane has a line for each of them, until the file says `activity_each_process`: yes in a person's own window, so that
/// every process of a tab is shown (his b4160, as Rex Beta shows each process), and no in a window that a script drives and in a unit test, as it always was. A file that says
/// `activity_each_process = false` keeps the one row. It is this one line, and `config::activity_default_tests` pins it and that the file's template and the reference say the same.
pub const EACH_PROCESS_UNTIL_SAID: bool = true;

/// What a file that does not say `activity_each_process` gives this window.
fn each_process_unsaid() -> bool {
    persons_own_window() && EACH_PROCESS_UNTIL_SAID
}

/// How the list of what goes on (the eye at the top of the vertical tabs) is put in order, as `eye_group` says it (build129, t4, b677):
/// `session` is the list as it always was (the tabs in the order of their sessions, under their projects), `needs_you` puts what needs the
/// person first (what asks, what failed, what finished unseen, what works, the rest: the one order of agents, `activity::rank`), the
/// tabs of one state staying in the order they have. It changes the list of what goes on only: with the eye off every tab is listed in
/// the order of the tabs, whatever this says.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EyeGroup {
    #[default]
    Session,
    NeedsYou,
}

impl EyeGroup {
    /// What a person's own window has until the file says `eye_group`: what needs the person first, which is how Rex Beta groups its Activity (his b4160). A file that says
    /// `eye_group = "session"` keeps the order of the sessions, and the menu of the funnel has both words. It is this one line, and `config::activity_default_tests` pins this word and that
    /// the file's template and the reference name the same one.
    pub const UNTIL_SAID: EyeGroup = EyeGroup::NeedsYou;

    /// What a file that does not say `eye_group` gives this window: the word above in a person's own window, the order of the sessions in a window that a script drives and in a unit test.
    fn unsaid() -> EyeGroup {
        if persons_own_window() { EyeGroup::UNTIL_SAID } else { EyeGroup::default() }
    }

    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            EyeGroup::Session => "session",
            EyeGroup::NeedsYou => "needs_you",
        }
    }
}

/// How the tabs of the list at the side are put in order, as `list_sort` says it: `tabs` is the list as it always was, the tabs in the order a person put them in; `updated` puts the tab that
/// something happened in last first, `created` the tab that was opened last first, and `title` goes by the names, A to Z. A project's heading keeps its place under each of them and its
/// tabs are put in order under it, the pinned tabs stay the first group, and what is in no project the last. It changes the list at the side only: the strip along the top is not touched,
/// and the list of what goes on in the order of `eye_group = "needs_you"` has its own order.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ListSort {
    #[default]
    Tabs,
    Updated,
    Created,
    Title,
}

impl ListSort {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            ListSort::Tabs => "tabs",
            ListSort::Updated => "updated",
            ListSort::Created => "created",
            ListSort::Title => "title",
        }
    }
}

/// What a row of a Thread says in the list of the vertical tabs and in the Sessions panel, as `list_rows` says it (build138, t3): `title` is the name
/// alone, the one calm line of 32 points that `build130_tab_list_one_list` drew, and `with_model` adds ONE more quiet line under the name, the agent's
/// word and the model it runs on (`Claude Code, Sonnet 5.5`), which makes the row as tall as the eye's row. The default is `title`, so a file that does
/// not say it has the list as it was.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ListRows {
    #[default]
    Title,
    WithModel,
}

impl ListRows {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            ListRows::Title => "title",
            ListRows::WithModel => "with_model",
        }
    }

    /// Whether the rows of Threads say their model under the name.
    pub fn shows_model(self) -> bool {
        self == ListRows::WithModel
    }

    /// The choice that a switch of Settings or the palette's one command stands for: on is `with_model`.
    pub fn from_switch(on: bool) -> ListRows {
        if on { ListRows::WithModel } else { ListRows::Title }
    }
}

/// The order of the buttons in the head and in the foot of the list of the vertical tabs, as `list_buttons` says it: `standard` is what the window has always done (the head from the button that puts the
/// list away to the search, the foot from the funnel to the plus, and a list at the right edge as the mirror of the head), and `reversed` turns both rows round. The buttons are the same and stand in the
/// same rows (`chrome_buttons` says which are drawn and where); only their order moves. It is read with the list of the vertical tabs and does nothing with the tabs along the top, which have none.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ListButtons {
    #[default]
    Standard,
    Reversed,
}

impl ListButtons {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            ListButtons::Standard => "standard",
            ListButtons::Reversed => "reversed",
        }
    }

    /// Whether the rows of the head and of the foot are turned round.
    pub fn is_reversed(self) -> bool {
        self == ListButtons::Reversed
    }
}

/// The order that the projects stand in in the list of the vertical tabs, as `project_order` says it: `hand` is the order the list has always had (the projects in the order of their first tab, which a drag of a
/// heading changes), `recent` puts the project that was worked in last first, and `created` the project whose folder is the newest. The default is `hand`, so a file that does not say it has the list as it was.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProjectOrder {
    #[default]
    Hand,
    Recent,
    Created,
}

impl ProjectOrder {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            ProjectOrder::Hand => "hand",
            ProjectOrder::Recent => "recent",
            ProjectOrder::Created => "created",
        }
    }
}

/// Which edge of the screen the rail is on.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RailSide {
    Left,
    #[default]
    Right,
}

impl RailSide {
    pub fn flipped(self) -> RailSide {
        match self {
            RailSide::Left => RailSide::Right,
            RailSide::Right => RailSide::Left,
        }
    }
}

/// The rail: agents at the edge of the screen, and a card to answer them.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct RailConfig {
    pub show: RailShow,
    pub side: RailSide,
    /// How many seconds an answer picked on the card waits before it is
    /// sent, in which Esc takes it back. 0 sends it at once.
    pub undo: f32,
    /// A key that brings the card of the agent that wants the user most,
    /// from anywhere, ready to be answered with the number keys. Empty for
    /// none.
    pub key: String,
    /// Whether the agents that run outside Cursio (a chat of Cursor, a session in iTerm or over ssh) and say how they are through their hooks are taken in,
    /// and shown on the rail under the ones in panes. Off until a person turns it on: the rail is the agents of Cursio's own panes.
    pub outside: bool,
    /// Whether Ctrl-Opt-1 to Ctrl-Opt-9 open the card of the first nine tiles, from anywhere (a key is held only for a tile that is drawn).
    pub tile_keys: bool,
    /// Whether the trackpad gives a soft tap when a pull of the rail comes to the point where it counts, when the rail is pinned out or given back, and when a pane divider that is
    /// dragged takes the middle of its panes (b3438).
    pub haptics: bool,
    /// Whether a small plate comes out of the rail's rest for a few seconds when an agent finishes (`briefly`), or never.
    pub peeks: RailPeeks,
}

impl Default for RailConfig {
    fn default() -> Self {
        RailConfig {
            show: RailShow::default(),
            side: RailSide::default(),
            undo: 2.0,
            key: key_at_start(ANSWER_KEY),
            outside: false,
            tile_keys: true,
            haptics: true,
            peeks: RailPeeks::default(),
        }
    }
}

/// Pointing at the screen: a frame drawn round something, and a picture of what
/// is inside it for the agent in the pane you are in.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct RegionConfig {
    pub enabled: bool,
    /// Modifiers and a key, joined by dashes, as for the window.
    pub key: String,
    /// Listen for what you say about it once the frame is drawn, when
    /// dictation is on: the words are typed after the picture.
    pub talk: bool,
}

impl Default for RegionConfig {
    fn default() -> Self {
        RegionConfig { enabled: true, key: "ctrl-alt-p".to_string(), talk: true }
    }
}

/// The capture of the window in front by one key (b2604): a picture of the window of any app goes on the line of the Thread that has the focus, and nothing is
/// sent. Off until a person switches it on (Settings, macOS permissions): it needs a leave of macOS, and its key is taken from the other programs only then.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct CaptureConfig {
    pub enabled: bool,
    /// Modifiers and a key, joined by dashes, as for the window.
    pub key: String,
    /// Whether the words that the window shows (as Accessibility gives them) go along with the picture. Off until a person switches it on: it needs a leave of macOS of its own.
    pub text: bool,
}

impl Default for CaptureConfig {
    fn default() -> Self {
        CaptureConfig { enabled: false, key: CAPTURE_KEY.to_string(), text: false }
    }
}

/// What a million tokens cost, of each kind (see `sessions::Usage`).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Price {
    /// What a model is given that it has not read before.
    pub fresh: f64,
    /// What it wrote.
    pub out: f64,
    /// What it read again from its cache.
    pub cached: f64,
}

/// What the agents used, said in money too, when the prices are given. Nothing is guessed: prices
/// change, and are the user's to put in; with none, only tokens are said.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct UsageConfig {
    /// Written before an amount.
    pub currency: String,
    pub claude: Option<Price>,
    pub codex: Option<Price>,
    pub omp: Option<Price>,
}

impl Default for UsageConfig {
    fn default() -> Self {
        UsageConfig { currency: "$".to_string(), claude: None, codex: None, omp: None }
    }
}

impl UsageConfig {
    /// The price of each agent, in the order of `sessions::Kinds`.
    pub fn prices(&self) -> [Option<Price>; 3] {
        [self.claude, self.codex, self.omp]
    }
}

/// What Cursio's tools may do for an agent that has them on its list (the
/// settings' Agents page, or `cursio mcp install`).
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ToolsSet {
    /// Run agents in Cursio's panes, use a browser of Cursio's own, and look at the project (its files, what changed) and
    /// start and archive tasks.
    #[default]
    Panes,
    /// The same, to look at only: nothing is typed, nothing is clicked, no task is made.
    Look,
    /// All of it, and the screen (pictures of windows, the mouse, the keyboard), and what commits, pushes and opens pull
    /// requests.
    Screen,
}

impl ToolsSet {
    /// How `cursio mcp` is started for an agent that is given them.
    pub fn options(self) -> crate::mcp::Options {
        self.options_on(crate::win_help::here())
    }

    /// `options` for the system that `windows` says: the third level is every group that the system serves (`Group::served_on`), so that on Windows what is written to the list of an agent has no `--screen` in it.
    pub fn options_on(self, windows: bool) -> crate::mcp::Options {
        let options = crate::mcp::Options::default();
        match self {
            ToolsSet::Panes => options,
            ToolsSet::Look => crate::mcp::Options { read_only: true, ..options },
            ToolsSet::Screen => crate::mcp::Options { groups: crate::mcp::Group::served_on(windows), ..options },
        }
    }
}

/// Cursio's tools, for the agents that are given them.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct ToolsConfig {
    pub set: ToolsSet,
}

/// Where the helpers that a Manager starts first stand, as `[orchestration] helpers_open` says it (`design38_helpers_fold`): in a tab of their own, listed under
/// the Manager's row in the vertical tabs (`tab`, the default: the Manager keeps the whole of its window), or beside the Manager in its tab while there is room
/// for them (`beside`, what the window did before: the first helper at the right of the Manager, the second under the first, the rest in tabs). A word that is
/// neither is a mistake of the file, which is told with its line and read as the default, as every other key's is.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum HelpersOpen {
    #[default]
    Tab,
    Beside,
}

impl HelpersOpen {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            HelpersOpen::Tab => "tab",
            HelpersOpen::Beside => "beside",
        }
    }
}

/// How long the tab of a helper stays once the helper has finished and what it said was looked at, as `[orchestration] helpers_close` says it: `never` (the default: the tab stays until
/// a hand closes it, as it always has) or `5m`, `30m` or `1h`, after which the window closes it. `workspace/helper_close.rs` says which tabs: one that is pinned, in front, or that has
/// anything of the helper still at work, queued or unsent is never closed. A word that is none of these is a mistake of the file, which is told with its line.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq, Hash)]
pub enum HelpersClose {
    #[default]
    #[serde(rename = "never")]
    Never,
    #[serde(rename = "5m")]
    After5,
    #[serde(rename = "30m")]
    After30,
    #[serde(rename = "1h")]
    After60,
}

impl HelpersClose {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            HelpersClose::Never => "never",
            HelpersClose::After5 => "5m",
            HelpersClose::After30 => "30m",
            HelpersClose::After60 => "1h",
        }
    }

    /// How long a helper's tab must have stood calm before it is closed; none where it is never closed.
    pub fn after(self) -> Option<std::time::Duration> {
        match self {
            HelpersClose::Never => None,
            HelpersClose::After5 => Some(std::time::Duration::from_secs(5 * 60)),
            HelpersClose::After30 => Some(std::time::Duration::from_secs(30 * 60)),
            HelpersClose::After60 => Some(std::time::Duration::from_secs(60 * 60)),
        }
    }
}

/// Limits on how agents in panes may start other panes and subagents (`cursio agent start`, `cursio spawn`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct OrchestrationConfig {
    /// Whether an agent in a pane may start helpers: other agents, in panes of their own.
    pub enabled: bool,
    /// How deep a chain of subagents may go from a root agent (1 allows a root agent and its direct subagents).
    pub max_depth: u32,
    /// How many helpers one Manager may have at work at once: agents that are starting, working or waiting for the person. A helper that is done or
    /// has failed takes no place, nor does a shell or a pane that has ended; every pane it keeps open, those too, is held to four times this number
    /// and to 64 at most (`server::open_ceiling`).
    pub max_children: u32,
    /// How many panes one `cursio tab new` / `tab_open` call may open in a tab.
    #[serde(default = "default_max_tab_panes")]
    pub max_tab_panes: u32,
    /// Where a helper opens when it was started from a pane: in a tab of its own under the Manager's row (`tab`), or beside the Manager (`beside`).
    pub helpers_open: HelpersOpen,
    /// How long the tab of a helper that has finished and was looked at stays before the window closes it: `never` (the default), `5m`, `30m` or `1h`.
    pub helpers_close: HelpersClose,
    /// The Computers that a Manager's NEW workers may be put on when its call says `--anywhere` (`[[orchestration.computer]]`), in the order the person wrote them. None are listed until the
    /// person lists one: a Computer that is not here is never chosen, however well it would fit, and `--anywhere` with none listed is refused.
    #[serde(rename = "computer", skip_serializing_if = "Vec::is_empty")]
    pub computers: Vec<ComputerForWorkers>,
}

/// One Computer that new workers may be put on (`[[orchestration.computer]]`): the person's word that it may, how many, and where the projects are kept there. Cursio copies nothing to it
/// and gives it no right: the agent, its account and the project must already be there, and a Computer that does not say so is not chosen (`dispatch`).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct ComputerForWorkers {
    /// The `name` of a `[[machine]]`.
    pub name: String,
    /// How many workers of Cursio's may be at work there at once, all Managers together (`1` when left out; `0` takes the Computer back without taking it out of the file).
    pub workers: u32,
    /// The folders there that each hold a clone of a project, one folder for each clone: the Computer is chosen for a project only when one of them is a clone of it.
    pub folders: Vec<String>,
}

impl Default for ComputerForWorkers {
    fn default() -> Self {
        Self { name: String::new(), workers: 1, folders: Vec::new() }
    }
}

fn default_max_tab_panes() -> u32 {
    8
}

impl Default for OrchestrationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_depth: 1,
            max_children: 6,
            max_tab_panes: default_max_tab_panes(),
            helpers_open: HelpersOpen::default(),
            helpers_close: HelpersClose::default(),
            computers: Vec::new(),
        }
    }
}

/// What the agent of one of Cursio's threads is given of Cursio's tools, through the session itself (`cursio acp --tools`):
/// none, which is what the CLI starts unless `--tools` is given; what only looks; the panes and the browser; or those and the screen.
/// A new thread in the window takes the level of the Tools page unless `chat_tools` says otherwise.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChatTools {
    #[default]
    None,
    Read,
    Panes,
    All,
}

impl ChatTools {
    /// The level that a word names (`--tools` and the config say it with the same four).
    pub fn parse(word: &str) -> Option<ChatTools> {
        match word.trim().to_ascii_lowercase().as_str() {
            "none" => Some(ChatTools::None),
            "read" => Some(ChatTools::Read),
            "panes" => Some(ChatTools::Panes),
            "all" => Some(ChatTools::All),
            _ => None,
        }
    }

    /// The word for it.
    pub fn word(self) -> &'static str {
        match self {
            ChatTools::None => "none",
            ChatTools::Read => "read",
            ChatTools::Panes => "panes",
            ChatTools::All => "all",
        }
    }

    /// The level that goes with what the Tools page has chosen for the agents that are given the tools.
    pub fn of(set: ToolsSet) -> ChatTools {
        match set {
            ToolsSet::Panes => ChatTools::Panes,
            ToolsSet::Look => ChatTools::Read,
            ToolsSet::Screen => ChatTools::All,
        }
    }

    /// What follows `mcp` when the agent of the thread starts `cursio mcp`; none where the level gives no tools.
    pub fn serve(self) -> Option<&'static [&'static str]> {
        match self {
            ChatTools::None => None,
            ChatTools::Read => Some(&["--read-only"]),
            ChatTools::Panes => Some(&[]),
            ChatTools::All => Some(&["--all"]),
        }
    }
}

/// What the plus of the bar, the New Tab key, the first button of the window with no tab open and the first tab of a window with nothing
/// saved open (`new_tab`): a Thread, which is the page of tiles where a person chooses the agent (or a Terminal) and then talks with it, or a Terminal, a plain shell with no page. The other one has a key of its own either way (Option-Command-N for
/// a Thread, Option-Command-T for a Terminal).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum NewTabOpens {
    #[default]
    Thread,
    Terminal,
}

impl NewTabOpens {
    /// What a new tab opens when the config does not say: a Thread, except in a window that a script drives (`CURSIO_SCRIPT`), where it
    /// is a Terminal, as it was before a Thread came first, so that the scripts and scenes that press the plus or New Tab and expect a
    /// shell stay as they are. `scripted` is whether a script drives the window; the one place that asks the environment is `Config::new_tab`.
    /// A person's window never has that variable (only the harness sets it), and a person's own `new_tab` is read first in either case.
    pub fn unsaid(scripted: bool) -> NewTabOpens {
        if scripted { NewTabOpens::Terminal } else { NewTabOpens::Thread }
    }

    /// The word that the file has for it (`new_tab = "terminal"`), as the settings row writes it.
    pub fn word(self) -> &'static str {
        match self {
            NewTabOpens::Thread => "thread",
            NewTabOpens::Terminal => "terminal",
        }
    }
}

/// How the work of a turn is set in a Thread (`thread_calls`): `grouped`, where a run of two or more thoughts or calls with nothing said between
/// them is ONE closed line while the agent works (a press opens its rows), or `every`, where each call is a row of its own, open while the turn goes on
/// and folded into a line at its end, as a Thread was set before the choice. The two ways that Cursor has beside them (b3269): `diff-focus`, a row for each call as `every` has it, with an edit open to its
/// diff, and `detailed`, the same with a command open to what it printed too; neither folds its rows into a line when the turn ends, since what they are for is to leave the diffs and the output in sight.
///
/// The one key says what a Thread shows of the agent's work at all (his A1163d: the rows `Show thinking`, `Calls in a Thread` and `Hide calls` of Settings were one fact in three), so it has three
/// words more that are no way to set calls: `quiet` (a call that worked has no row, as `hide_calls = "worked"`), `no-thinking` (the thoughts have none, as `show_thoughts = false`) and `answers`
/// (no call has a row and no thought has, as `hide_calls = "answers"`). They set the calls that are left as `grouped` does. A Thread is never given one of them: it asks `Config::thread_calls`, which
/// answers the way the calls are set (`layout`), and `Config::hide_calls` and `Config::show_thoughts`, which answer from these three words when the key has one and from their own older keys as ever when it has not.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThreadCalls {
    #[default]
    Grouped,
    Every,
    #[serde(rename = "diff-focus")]
    DiffFocus,
    Detailed,
    /// A call that worked has no row; one that is at work, was stopped or failed keeps its one, and the thoughts are shown.
    Quiet,
    /// Calls have their rows, grouped, and the thoughts have none.
    #[serde(rename = "no-thinking")]
    NoThinking,
    /// What the agent says and what the person says: no call has a row (but one that failed or asks) and no thought has.
    Answers,
}

impl ThreadCalls {
    /// What a Thread has when the config does not say: `grouped`, except in a window that a script drives (`CURSIO_SCRIPT`) and in a test, where it is
    /// `every`, as the rows were before the choice, so that the scripts and scenes that name the rows of a call stand as they were. `scripted` is whether
    /// a script drives the window; the one place that asks the environment is `Config::thread_calls`. A person's own `thread_calls` is read first.
    pub fn unsaid(scripted: bool) -> ThreadCalls {
        if scripted { ThreadCalls::Every } else { ThreadCalls::Grouped }
    }

    /// The word that the file has for it (`thread_calls = "every"`), as the settings row writes it.
    pub fn word(self) -> &'static str {
        match self {
            ThreadCalls::Grouped => "grouped",
            ThreadCalls::Every => "every",
            ThreadCalls::DiffFocus => "diff-focus",
            ThreadCalls::Detailed => "detailed",
            ThreadCalls::Quiet => "quiet",
            ThreadCalls::NoThinking => "no-thinking",
            ThreadCalls::Answers => "answers",
        }
    }

    /// The way the calls that have a row are set: the word itself for the four ways, and `grouped` for the three words that only say which rows there are (`quiet`, `no-thinking`, `answers`).
    pub fn layout(self) -> ThreadCalls {
        match self {
            ThreadCalls::Quiet | ThreadCalls::NoThinking | ThreadCalls::Answers => ThreadCalls::Grouped,
            way => way,
        }
    }

    /// Whether the word is one of the three that say which rows a Thread has (`quiet`, `no-thinking`, `answers`) and no way of setting the calls: it then answers for `hide_calls` and `show_thoughts` too.
    pub fn says_what_shows(self) -> bool {
        self.layout() != self
    }

    /// Whether an edit is open to its diff at rest (`diff-focus` and `detailed`).
    pub fn opens_diffs(self) -> bool {
        matches!(self, ThreadCalls::DiffFocus | ThreadCalls::Detailed)
    }

    /// Whether a command is open to what it printed at rest (`detailed`).
    pub fn opens_output(self) -> bool {
        self == ThreadCalls::Detailed
    }

    /// Whether the rows of the work of a turn stay as they are when the turn ends, and are not folded into one line (`diff-focus` and `detailed`).
    pub fn keeps_work_open(self) -> bool {
        matches!(self, ThreadCalls::DiffFocus | ThreadCalls::Detailed)
    }
}

/// Which of the calls of a turn a Thread leaves out of its rows (`hide_calls`): `none`, as it has always been (every call has its row), `worked` (a call that
/// ended well has none; one that is at work, was stopped or failed keeps its row), `all` (no call has a row, whatever state it is in) and `answers` (what `all`
/// leaves out, and the thoughts too, so that what the agent says and what the person says is what is left). A call that failed or that asks (a question stands for it)
/// is never left out, whatever this says: a Thread that hid it would hide the one thing that wants a look. What was left out stays in the session, and the rows come
/// back with the word `none`.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum HideCalls {
    #[default]
    #[serde(rename = "none")]
    Nothing,
    Worked,
    All,
    Answers,
}

impl HideCalls {
    /// The word that the file has for it (`hide_calls = "worked"`); the tests read it back, and no row writes it since the one choice `Thread detail` took its place.
    #[cfg(any(test, test_support))]
    pub fn word(self) -> &'static str {
        match self {
            HideCalls::Nothing => "none",
            HideCalls::Worked => "worked",
            HideCalls::All => "all",
            HideCalls::Answers => "answers",
        }
    }
}

/// Which key sends a message from the field of a Thread (`send_with`): `return`, as it has always been (Shift and Return begin another line), or `command-return`,
/// where Command and Return sends and Return begins another line as Shift and Return does, for a person who writes messages of several paragraphs. On a PC the
/// two are Enter and Ctrl and Enter.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum SendWith {
    #[default]
    #[serde(rename = "return")]
    Return,
    #[serde(rename = "command-return")]
    CommandReturn,
}

impl SendWith {
    /// The word that the file has for it (`send_with = "command-return"`), as the settings row writes it.
    pub fn word(self) -> &'static str {
        match self {
            SendWith::Return => "return",
            SendWith::CommandReturn => "command-return",
        }
    }
}

/// What the key that sends does while the agent works (`send_while_working`): `queue`, as it has always been (the message waits in the strip over the field until
/// the turn ends), or `steer` (the message goes into the turn at once, where the agent takes a message into a turn). An agent that cannot take one queues it
/// whichever is chosen. Where Return is the key that sends, Command and Return does the other of the two.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SendWhileWorking {
    #[default]
    Queue,
    Steer,
}

impl SendWhileWorking {
    /// The word that the file has for it (`send_while_working = "steer"`), as the settings row writes it.
    pub fn word(self) -> &'static str {
        match self {
            SendWhileWorking::Queue => "queue",
            SendWhileWorking::Steer => "steer",
        }
    }
}

/// What `Send now` does with a message that waits while the agent has a turn at work (`queue_send_now`): `interrupt` (not
/// said) stops the turn and sends the message first, as a turn of its own, whichever agent it is; `steer` puts it into the turn at once, where the agent takes a message into a turn
/// (an agent that cannot stops the turn, as `interrupt` does). It is the press on a line of the queue, in the menu of the line or by the keys of the queue; the key of the field that
/// sends is the other choice (`send_while_working`) and is not changed by this one.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum QueueSendNow {
    #[default]
    Interrupt,
    Steer,
}

impl QueueSendNow {
    /// The word that the file has for it (`queue_send_now = "steer"`), as the settings row writes it.
    pub fn word(self) -> &'static str {
        match self {
            QueueSendNow::Interrupt => "interrupt",
            QueueSendNow::Steer => "steer",
        }
    }
}

/// How wide the column of a Thread is at most (`thread_width`): `narrow` (a little less than it was), `normal` (780 points, the width it has always had) or `wide` (no cap:
/// the messages and the field are as wide as the pane). A pane that is narrower than the column has all of itself either way.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThreadWidth {
    Narrow,
    #[default]
    Normal,
    Wide,
}

impl ThreadWidth {
    /// The word that the file has for it (`thread_width = "wide"`), as the settings row writes it.
    pub fn word(self) -> &'static str {
        match self {
            ThreadWidth::Narrow => "narrow",
            ThreadWidth::Normal => "normal",
            ThreadWidth::Wide => "wide",
        }
    }
}

/// How big the agent's words are in a Thread, apart from the size of the window (`thread_text`): `small` (a step under), `normal` (15 points, the size it has always had) or `large` (a step over).
/// Only the agent's own words are set by it: the messages of the person, the code, the rows of work and the field keep their size.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThreadText {
    Small,
    #[default]
    Normal,
    Large,
}

impl ThreadText {
    /// The word that the file has for it (`thread_text = "large"`), as the settings row writes it.
    pub fn word(self) -> &'static str {
        match self {
            ThreadText::Small => "small",
            ThreadText::Normal => "normal",
            ThreadText::Large => "large",
        }
    }
}

/// What goes along when a Thread is switched to another agent and nothing was chosen on the switch of its hand-off door (`switch_carries`): `everything`
/// (what a hand-off always carried: the goal, what was asked, the files, the plan and where it stopped), `summary` (the goal, the plan and where it stopped,
/// with the uncommitted changes as a git diff) or `plan` (the goal, the plan and the to-dos, and nothing of what was said). The switch of the door says the
/// same three for one Thread alone, and wins for it.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SwitchCarries {
    #[default]
    Everything,
    Summary,
    Plan,
}

impl SwitchCarries {
    /// The word that the file has for it (`switch_carries = "summary"`), as the settings row writes it.
    pub fn word(self) -> &'static str {
        match self {
            SwitchCarries::Everything => "everything",
            SwitchCarries::Summary => "summary",
            SwitchCarries::Plan => "plan",
        }
    }

    /// The level of a hand-off that it stands for.
    pub fn mode(self) -> crate::handoff::HandoffMode {
        match self {
            SwitchCarries::Everything => crate::handoff::HandoffMode::Full,
            SwitchCarries::Summary => crate::handoff::HandoffMode::SummaryAndDiff,
            SwitchCarries::Plan => crate::handoff::HandoffMode::PlanOnly,
        }
    }
}

/// How long a Thread must be quiet before its agent is let go of to save memory, and the next message brings it back (`workspace/asleep.rs`).
/// `Off` is the way it was before this existed: a Thread keeps its agent for as long as it is open. A Thread whose agent cannot come back from
/// its session with certainty is never let go of, whatever this says.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum ThreadSleep {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "10m")]
    After10,
    #[default]
    #[serde(rename = "30m")]
    After30,
}

impl ThreadSleep {
    /// The word for it, as the config says it.
    pub fn word(self) -> &'static str {
        match self {
            ThreadSleep::Off => "off",
            ThreadSleep::After10 => "10m",
            ThreadSleep::After30 => "30m",
        }
    }

    /// How long a Thread must have been quiet; none where it is never let go of.
    pub fn after(self) -> Option<std::time::Duration> {
        match self {
            ThreadSleep::Off => None,
            ThreadSleep::After10 => Some(std::time::Duration::from_secs(10 * 60)),
            ThreadSleep::After30 => Some(std::time::Duration::from_secs(30 * 60)),
        }
    }
}

/// Which releases the check of Cursio's own version reads (`update_channel`, `build135_updates_download` t5). `Stable` is what it always was: the release
/// that GitHub calls the latest (`releases/latest`, which never names a pre-release). `Preview` reads the list of the repository's releases and takes the
/// newest tag that is a version, whether or not it is marked as a pre-release. There is no third channel: no build of every commit exists.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum UpdateChannel {
    #[default]
    #[serde(rename = "stable")]
    Stable,
    #[serde(rename = "preview")]
    Preview,
}

impl UpdateChannel {
    /// The word for it, as the config says it.
    pub fn word(self) -> &'static str {
        match self {
            UpdateChannel::Stable => "stable",
            UpdateChannel::Preview => "preview",
        }
    }
}

/// What the number on the Dock icon counts (`dock_badge_counts`, `build105`). `Waiting` is the agents that ask for the person, as it always
/// was; `WaitingAndDone` adds each tab whose agent finished or failed while nobody looked, until somebody looks at it
/// (`workspace/dock_count.rs`).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum DockCounts {
    #[default]
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "waiting_and_done")]
    WaitingAndDone,
}

impl DockCounts {
    /// Whether this choice adds the tabs that ended to the asks: it is what the Error and the Done Badge cells are where the file does not
    /// say them (`grid::NotificationConfig::cell`), both on with `waiting_and_done` and both off with `waiting`.
    pub fn ended_too(self) -> bool {
        self == DockCounts::WaitingAndDone
    }
}

/// What a program in a pane may do with the clipboard, by the escape sequence OSC 52. Reading it is never allowed: a
/// program that asks is told it is empty.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ClipboardOsc52 {
    /// It may put text there: tmux and vim over ssh copy to the computer in front of you that way.
    #[default]
    Write,
    /// It may do nothing.
    Off,
}

/// Another computer whose shells Cursio shows, over ssh.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct MachineConfig {
    /// What the chip in the bar says.
    pub name: String,
    /// Whatever `ssh` takes: `user@host`, or a name from `~/.ssh/config`.
    pub host: String,
    /// Where Cursio is on that computer. Looked for on the usual paths by
    /// default.
    #[serde(default)]
    pub command: Option<String>,
    /// More arguments for `ssh`, such as `["-p", "2222"]`.
    #[serde(default)]
    pub ssh_args: Vec<String>,
    /// Keep an eye on the agents there whether or not the computer is open in a window: now and then the window asks
    /// it (`cursio ps`, over the same ssh, never with a password) and the rail shows what it says. Off unless asked for.
    #[serde(default)]
    pub watch: bool,
}

/// What the window says, once, at its start, of the Computers that its layout had open and the settings no longer have (b1623): which they
/// are, and that they are not in the settings any more. It said nothing, and a Computer that was open yesterday was not there today with no
/// word of why. None where there is none; a name is said once however often the layout has it, and the names after the third are counted.
pub fn computers_gone_words(names: &[&str]) -> Option<String> {
    let mut named: Vec<&str> = Vec::new();
    for name in names.iter().map(|name| name.trim()).filter(|name| !name.is_empty()) {
        if !named.contains(&name) {
            named.push(name);
        }
    }
    let quoted: Vec<String> = named.iter().map(|name| format!("\"{name}\"")).collect();
    let listed = match quoted.as_slice() {
        [] => return None,
        [one] => one.clone(),
        [first, second] => format!("{first} and {second}"),
        [first, second, third] => format!("{first}, {second} and {third}"),
        [first, second, third, rest @ ..] => format!("{first}, {second}, {third} and {} more", rest.len()),
    };
    Some(if named.len() == 1 {
        format!("The Computer {listed} is no longer in your settings, so it was not opened")
    } else {
        format!("The Computers {listed} are no longer in your settings, so they were not opened")
    })
}

/// A port of another computer made a port of this one over ssh, for as long as that computer is open: one `[[forward]]`
/// each. What is left out of the file is what Cursio says: the port is the same on both sides, and the forward is on.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ForwardConfig {
    /// What the entry is called in the file, and by the settings: the computer and the port here (`devbox:3000`).
    #[serde(default)]
    pub name: String,
    /// The `name` of the `[[machine]]` whose port it is.
    pub machine: String,
    /// The port on this Mac that is listened on (1024 or more), and the one there that it leads to.
    #[serde(deserialize_with = "port_number")]
    pub local: u16,
    #[serde(default, deserialize_with = "port_number")]
    pub remote: u16,
    /// What it is for, shown beside it.
    #[serde(default)]
    pub label: Option<String>,
    /// Whether it is made. One that is off stays written down.
    #[serde(default = "yes")]
    pub on: bool,
}

/// A port, written as a number or as a string of digits: from 1 to 65535, or the config is not read (and says so).
fn port_number<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<u16, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Number {
        Int(i64),
        Text(String),
    }
    let number = match Number::deserialize(deserializer)? {
        Number::Int(number) => Some(number),
        Number::Text(text) => text.trim().parse::<i64>().ok(),
    };
    number
        .and_then(|number| u16::try_from(number).ok())
        .filter(|number| *number != 0)
        .ok_or_else(|| serde::de::Error::custom("a port is a number from 1 to 65535"))
}

/// What a schedule is called in the name of a pane: one word, without
/// the slash that separates a schedule from its run.
pub fn rig_word(name: &str) -> String {
    name.trim()
        .chars()
        .map(|c| if c.is_whitespace() || c == '/' || c.is_control() { '-' } else { c })
        .collect()
}

/// A schedule's name as the file compares names: the word of a pane (`rig_word`: a space or a slash is a dash) in the one form of the letters (`fold::lower`). The reader's check of a second schedule
/// of that name and the writer's find of the entry to change (`config_edit`) both ask it, so that what one calls the same name the other does too. It is not `fold::held`, which joins the words of a name and
/// lets a slash be: a schedule's name is a part of the name of a pane, which a slash would cut in two.
pub fn rig_held(name: &str) -> String {
    crate::fold::lower(&rig_word(name))
}

// ---- schedules -------------------------------------------------------------------

/// What is done when a run is due while the one before it is still going.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Overlap {
    /// The new run is not made; the history says it was not.
    #[default]
    Skip,
    /// It waits for the one before it to end, and then starts; one at most waits.
    Queue,
}

fn yes() -> bool {
    true
}

fn an_hour() -> u32 {
    60
}

/// How long a schedule's name may be: it is the front of the name of every pane of its runs.
pub const MOST_SCHEDULE_NAME: usize = 20;

/// A run that starts by itself, on a time or an event: an agent or one program in a folder.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
// A word that is not known is a mistake that must not start an agent that was meant not to (`enable = false`).
#[serde(deny_unknown_fields)]
pub struct ScheduleConfig {
    /// What the history and the panes of its runs call it.
    pub name: String,
    /// When: `every 30m`, `daily 09:00`, `weekly mon 10:00`, a cron line, `on file_changed "glob"`, `on agent_done "NAME/SEAT"`, `on agent_failed "NAME/SEAT"`, `on github pr_opened`.
    pub when: String,
    /// The time zone of `when`, by its name (`Europe/Moscow`); by default this computer's.
    #[serde(default)]
    pub tz: Option<String>,
    /// What is typed in a pane: it runs where `project` is, and the pane ends with it.
    #[serde(default)]
    pub command: Option<String>,
    /// Where a `command` or an `agent` starts; `~` is the home folder. What waits for GitHub (`on github ...`) asks the repository of this folder.
    #[serde(default)]
    pub project: Option<String>,
    /// An agent that is started and given `prompt`; it is done when it says so.
    #[serde(default)]
    pub agent: Option<String>,
    /// What the agent is asked once it has come up.
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub on_overlap: Overlap,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// How long a run may take before it is called timed out; its panes are ended at twice that.
    #[serde(default = "an_hour")]
    pub max_minutes: u32,
    /// The computer it runs on: the name of a `[[machine]]`.
    #[serde(default)]
    pub machine: Option<String>,
    /// Written by the scheduler, never by a person, when a moment (`when = "at 2026-11-06 09:00"`) has run: the `when` that ran. The entry is done
    /// while this says the same moment as `when`, and is not any more when `when` is changed to another one.
    #[serde(default)]
    pub done: Option<String>,
    /// A cheap program that is asked first, in `project`, before a run that starts by itself (a run that a person starts by hand never asks it): the run goes on only if the
    /// program prints something. A run whose check printed nothing is told as quiet and starts nothing, so an agent is not woken, and no request is spent, for a look at nothing.
    #[serde(default)]
    pub only_if: Option<String>,
    /// One line of what the Automation is for, in the person's own words. Nothing starts from it.
    #[serde(default)]
    pub about: Option<String>,
}

/// Whether an optional word says something.
fn said(text: &Option<String>) -> Option<&str> {
    text.as_deref().map(str::trim).filter(|text| !text.is_empty())
}

impl ScheduleConfig {
    pub fn spec(&self) -> Result<crate::schedule::Spec, crate::schedule::SpecError> {
        crate::schedule::Spec::parse(&self.when)
    }

    /// The zone its times are on: the one it names, or this computer's.
    pub fn zone(&self) -> Result<crate::zone::Zone, String> {
        match said(&self.tz) {
            Some(name) => crate::zone::Zone::named(name),
            None => Ok(crate::zone::Zone::local()),
        }
    }

    pub fn machine_name(&self) -> Option<&str> {
        said(&self.machine)
    }

    /// Whether it is a moment that has run: `done` says the moment that `when` says now (it is read as a spec, so the spaces and the case of
    /// the words do not matter).
    pub fn is_done(&self) -> bool {
        let Some(done) = said(&self.done) else {
            return false;
        };
        matches!((crate::schedule::Spec::parse(done), self.spec()), (Ok(ran @ crate::schedule::Spec::Once { .. }), Ok(now)) if ran == now)
    }

    /// The program that is typed in a pane and ends with it.
    pub fn command_text(&self) -> Option<&str> {
        said(&self.command)
    }

    /// The agent that is started and asked `prompt`.
    pub fn agent_name(&self) -> Option<&str> {
        said(&self.agent)
    }

    /// Where a program or an agent starts.
    pub fn project_dir(&self) -> Option<&str> {
        said(&self.project)
    }

    pub fn prompt_text(&self) -> Option<&str> {
        said(&self.prompt)
    }

    /// The program that is asked before a run that comes by itself, and decides whether it goes on.
    pub fn only_if_text(&self) -> Option<&str> {
        said(&self.only_if)
    }

    /// What the Automation is for, in its owner's words.
    pub fn about_text(&self) -> Option<&str> {
        said(&self.about)
    }

    /// What is wrong with it, against the machines there are.
    fn mistake(&self, had_rig: bool, machines: &[MachineConfig]) -> Option<String> {
        let spec = match self.spec() {
            Ok(spec) => spec,
            Err(error) => return Some(format!("when = \"{}\": {error}", self.when)),
        };
        let zone = match self.zone() {
            Ok(zone) => zone,
            Err(error) => return Some(format!("tz: {error}")),
        };
        // A moment that has come is kept (it ran, or it is made up when the server starts); one more than ten years ahead is a mistake in typing.
        if let Err(error) = crate::schedule::Spec::parse_kept(&self.when, crate::scheduler::unix_now(), &zone) {
            return Some(format!("when = \"{}\": {error}", self.when));
        }
        if said(&self.command).is_some() && said(&self.agent).is_some() {
            return Some("says a command and an agent: it starts the one or the other".to_string());
        }
        if said(&self.command).is_none() && said(&self.agent).is_none() {
            if had_rig {
                return Some("this rule starts a rig, and rigs are gone: choose an agent or a command".to_string());
            }
            return Some("starts nothing: say `agent = \"claude\"`, or `command = \"...\"`".to_string());
        }
        // What waits for GitHub asks it in the folder of its project on this computer: with no project there is no repository to ask about, and on another computer the folder is not the one that is asked in.
        if matches!(spec, crate::schedule::Spec::Github { .. }) {
            if said(&self.project).is_none() {
                return Some("waits for GitHub, which is asked in a project's folder: say `project = \"~/code/app\"`".to_string());
            }
            if said(&self.machine).is_some() {
                return Some("waits for GitHub on this computer, so it cannot run on another one: leave `machine` out".to_string());
            }
        }
        if let Some(machine) = said(&self.machine)
            && !machines.iter().any(|one| one.name.trim().eq_ignore_ascii_case(machine))
        {
            return Some(format!("no machine is called {machine}"));
        }
        if said(&self.only_if).is_some() && said(&self.machine).is_some() {
            return Some("only_if is asked on this computer only, so it cannot go with machine".to_string());
        }
        None
    }
}

/// The `[[schedule]]` entries: each is read, and kept or not, by itself, so that one that is wrong is told and the
/// others still run (the rest of the file is read as a whole, and a wrong word in it is the whole file's).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Schedules {
    /// The entries that can run, in the order they are written.
    pub list: Vec<ScheduleConfig>,
    /// What is wrong with the ones that were left out, a line each.
    pub problems: Vec<String>,
    /// Indices in `list` before `settle` whose TOML table still had a `rig` key.
    legacy_rigs: Vec<usize>,
}

impl<'de> Deserialize<'de> for Schedules {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut schedules = Schedules::default();
        let toml::Value::Array(entries) = toml::Value::deserialize(deserializer)? else {
            schedules.problems.push("`schedule` is not a list of [[schedule]] tables".to_string());
            return Ok(schedules);
        };
        for (n, mut entry) in entries.into_iter().enumerate() {
            let name = entry.get("name").and_then(toml::Value::as_str).map(str::to_string);
            let had_rig = entry
                .as_table_mut()
                .and_then(|table| table.remove("rig"))
                .and_then(|rig| rig.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string))
                .is_some();
            match entry.try_into::<ScheduleConfig>() {
                Ok(schedule) => {
                    if had_rig {
                        schedules.legacy_rigs.push(schedules.list.len());
                    }
                    schedules.list.push(schedule);
                }
                Err(error) => schedules.problems.push(format!("{}: {}", Schedules::label(n, name.as_deref()), error.message())),
            }
        }
        Ok(schedules)
    }
}

impl Schedules {
    fn label(n: usize, name: Option<&str>) -> String {
        match name.map(str::trim) {
            Some(name) if !name.is_empty() => format!("schedule \"{name}\""),
            _ => format!("schedule number {}", n + 1),
        }
    }

    /// Keeps what can run, against the machines the file has: a name that is one word and not another's, a
    /// `when` that is a schedule, and an agent or a command.
    fn settle(&mut self, machines: &[MachineConfig]) {
        let legacy_rigs: std::collections::HashSet<usize> = std::mem::take(&mut self.legacy_rigs).into_iter().collect();
        let mut names = std::collections::HashSet::new();
        let mut kept = Vec::new();
        for (n, mut entry) in std::mem::take(&mut self.list).into_iter().enumerate() {
            let label = Schedules::label(n, Some(&entry.name));
            entry.name = rig_word(&entry.name);
            let wrong = if entry.name.is_empty() {
                Some("has no name".to_string())
            } else if entry.name.chars().count() > MOST_SCHEDULE_NAME {
                Some(format!("has a name of more than {MOST_SCHEDULE_NAME} characters, which is the front of its panes' names"))
            } else {
                entry.mistake(legacy_rigs.contains(&n), machines)
            };
            let wrong = wrong.or_else(|| (!names.insert(rig_held(&entry.name))).then(|| "is a second schedule of that name".to_string()));
            match wrong {
                Some(why) => self.problems.push(format!("{label}: {why}")),
                None => {
                    entry.max_minutes = entry.max_minutes.clamp(1, 10_080);
                    kept.push(entry);
                }
            }
        }
        self.list = kept;
    }
}

// ---- services --------------------------------------------------------------------

/// How many characters of the name of a service are kept: it is a word on a row of a list 268 points wide.
pub const MOST_SERVICE_NAME: usize = 40;

/// The longest command of a service that is kept. It is typed into a pane as it stands, so one that was cut would be another command: a longer
/// one is told and left out.
pub const MOST_SERVICE_COMMAND: usize = 1000;

/// A command that the person keeps for a project, one `[[service]]` each (R17): the Services list of a pane in that project shows it first, and
/// a click on its row types it into the pane as it stands. Nothing in the config's reader runs it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
// A word that is not known is a mistake, told with the entry, as for a schedule.
#[serde(deny_unknown_fields)]
pub struct ServiceConfig {
    /// The word on its row.
    pub name: String,
    /// What is typed in the pane, on one line.
    pub command: String,
    /// The folder of the project that it is for, written as a schedule's `project` is: `~` is the home folder.
    pub project: String,
}

/// The `[[service]]` entries: each is read, and kept or not, by itself, so that one that is wrong is told and the others still hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Services {
    /// The entries that can be listed, in the order they are written.
    pub list: Vec<ServiceConfig>,
    /// What is wrong with the ones that were left out, a line each.
    pub problems: Vec<String>,
}

impl<'de> Deserialize<'de> for Services {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut services = Services::default();
        let toml::Value::Array(entries) = toml::Value::deserialize(deserializer)? else {
            services.problems.push("`service` is not a list of [[service]] tables".to_string());
            return Ok(services);
        };
        for (n, entry) in entries.into_iter().enumerate() {
            let name = entry.get("name").and_then(toml::Value::as_str).map(str::to_string);
            match entry.try_into::<ServiceConfig>() {
                Ok(service) => services.list.push(service),
                Err(error) => services.problems.push(format!("{}: {}", Services::label(n, name.as_deref()), error.message())),
            }
        }
        Ok(services)
    }
}

impl Services {
    fn label(n: usize, name: Option<&str>) -> String {
        match name.map(str::trim) {
            Some(name) if !name.is_empty() => format!("service \"{name}\""),
            _ => format!("service number {}", n + 1),
        }
    }

    /// Keeps what can be listed: a name of one line (cut to `MOST_SERVICE_NAME` letters, by whole characters of a person's writing), a command of one
    /// line that is not longer than `MOST_SERVICE_COMMAND`, a folder; the first of two entries of one name for one folder is the one (one folder
    /// where the system reads the two spellings as one, `os_fs::same_place`: on Windows `C:\Work\App` and `c:/work/app\` are the same).
    fn settle(&mut self) {
        let home = crate::procinfo::home();
        let mut seen: Vec<(PathBuf, String)> = Vec::new();
        let mut kept = Vec::new();
        for (n, mut entry) in std::mem::take(&mut self.list).into_iter().enumerate() {
            let label = Services::label(n, Some(&entry.name));
            let bare = |text: &str| text.trim().to_string();
            entry.name = crate::graphemes::head(entry.name.trim(), MOST_SERVICE_NAME).trim_end().to_string();
            entry.command = bare(&entry.command);
            entry.project = bare(&entry.project);
            let lowered = crate::fold::lower(&entry.name);
            let wrong = if entry.name.is_empty() {
                Some("has no name")
            } else if entry.name.chars().any(char::is_control) {
                Some("has a name that is not one line of text")
            } else if entry.command.is_empty() {
                Some("has no command")
            } else if entry.command.chars().any(char::is_control) {
                Some("has a command that is not one line: a command is typed into a pane as it stands, so a line break is left out")
            } else if entry.command.chars().count() > MOST_SERVICE_COMMAND {
                Some("has a command that is too long to be typed into a pane")
            } else if entry.project.is_empty() {
                Some("has no project: the folder it is for")
            } else if crate::projects::expand_root(&entry.project, home.as_deref()).is_none() {
                Some("has a project that is not a whole path, nor one from the home folder (~/app)")
            } else if seen.iter().any(|(project, name)| *name == lowered && crate::os_fs::same_place(project, std::path::Path::new(&entry.project))) {
                Some("is a second service of that name for that folder")
            } else {
                seen.push((PathBuf::from(&entry.project), lowered));
                None
            };
            match wrong {
                Some(why) => self.problems.push(format!("{label}: {why}")),
                None => kept.push(entry),
            }
        }
        self.list = kept;
    }
}

/// The words of the asks of the Changes view (`[prompts]`): each is a sentence that goes on the agent's line, with `{branch}`, `{base}`,
/// `{folder}` and `{pull}` in it where the project's own are to stand. What is left out is the sentence Cursio has. A key that is not one of
/// the six is told, once (`cursio doctor`), and the others still hold, as one `[[schedule]]` that is wrong does not stop the rest.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PromptsConfig {
    pub git_commit: Option<String>,
    pub git_commit_push: Option<String>,
    pub git_pull_request: Option<String>,
    pub git_review: Option<String>,
    pub git_fix_comments: Option<String>,
    pub git_conflicts: Option<String>,
    /// What is wrong with the table, a line each.
    pub problems: Vec<String>,
}

impl PromptsConfig {
    /// The keys that `[prompts]` knows.
    pub const KEYS: [&'static str; 6] = ["git_commit", "git_commit_push", "git_pull_request", "git_review", "git_fix_comments", "git_conflicts"];

    /// What the file says for a key, when it says something.
    pub fn get(&self, key: &str) -> Option<&str> {
        match key {
            "git_commit" => &self.git_commit,
            "git_commit_push" => &self.git_commit_push,
            "git_pull_request" => &self.git_pull_request,
            "git_review" => &self.git_review,
            "git_fix_comments" => &self.git_fix_comments,
            "git_conflicts" => &self.git_conflicts,
            _ => &None,
        }
        .as_deref()
    }
}

impl<'de> Deserialize<'de> for PromptsConfig {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut prompts = PromptsConfig::default();
        let toml::Value::Table(table) = toml::Value::deserialize(deserializer)? else {
            prompts.problems.push("`prompts` is not a [prompts] table".to_string());
            return Ok(prompts);
        };
        for (key, value) in table {
            let slot = match key.as_str() {
                "git_commit" => &mut prompts.git_commit,
                "git_commit_push" => &mut prompts.git_commit_push,
                "git_pull_request" => &mut prompts.git_pull_request,
                "git_review" => &mut prompts.git_review,
                "git_fix_comments" => &mut prompts.git_fix_comments,
                "git_conflicts" => &mut prompts.git_conflicts,
                _ => {
                    prompts.problems.push(format!("prompts.{key} is not a key of [prompts] (they are {})", PromptsConfig::KEYS.join(", ")));
                    continue;
                }
            };
            match value {
                toml::Value::String(text) if !text.trim().is_empty() => *slot = Some(text.trim().to_string()),
                toml::Value::String(_) => prompts.problems.push(format!("prompts.{key} is empty: the sentence Cursio has is used")),
                _ => prompts.problems.push(format!("prompts.{key} is not text: the sentence Cursio has is used")),
            }
        }
        Ok(prompts)
    }
}

/// What a person changed about the keys: `[keys]`, a command named by its id (`next-tab`) and the chords that run it, and the one key that opens
/// a chain of two (`keymap_prefix`). A command the file does not name has the chords that Cursio gives it (`keymap/table.rs`), and a command
/// named with `[]` has none. The window reads it through `keymap`; the headless build only keeps and writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeysConfig {
    /// The keys of each command that the file names, by the command's id, each as a word: a chord (`cmd-shift-p`), a key after the prefix
    /// (`prefix c`), or a modifier tapped twice (`double-cmd`).
    pub rows: std::collections::BTreeMap<String, Vec<String>>,
    /// The key that opens a chain (`ctrl-b`, as tmux's), none when chains are off.
    pub prefix: Option<String>,
    /// The key modes the file defines, `[[key_mode]]` (`config/key_modes.rs`): the words only, kept whole; the window judges them (`keymap::modes`).
    pub modes: key_modes::KeyModes,
    /// The keys that run a program of the person's own, `[[key_run]]` (`config/key_runs.rs`): the words only, kept whole; the window judges them (`keymap::scripts`).
    pub runs: key_runs::KeyRuns,
    /// The keys that run several commands one after another, `[[key_commands]]` (`config/key_commands.rs`): the words only, kept whole; the window judges them (`keymap::run_commands`).
    pub commands: key_commands::KeyCommands,
    /// What is wrong with the table, a line each.
    pub problems: Vec<String>,
}

impl<'de> Deserialize<'de> for KeysConfig {
    /// `[keys]` is read as text and kept as it is, so that the headless build, which cannot name a chord, still keeps and writes it: a chord that
    /// is no key, and a command that does not exist, are told by the window (`keymap::edit::problems`). A command given one chord as a bare
    /// string has that one chord; a list of none is a command with no key.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut keys = KeysConfig::default();
        let toml::Value::Table(table) = toml::Value::deserialize(deserializer)? else {
            keys.problems.push("`keys` is not a [keys] table".to_string());
            return Ok(keys);
        };
        for (id, value) in table {
            let words: Vec<toml::Value> = match value {
                toml::Value::Array(items) => items,
                one @ toml::Value::String(_) => vec![one],
                _ => {
                    keys.problems.push(format!("keys.{id} is not a chord or a list of chords: it keeps the keys Cursio gives it"));
                    continue;
                }
            };
            let mut chords = Vec::new();
            let mut whole = true;
            for word in words {
                match word {
                    toml::Value::String(text) if !text.trim().is_empty() => chords.push(text.trim().to_string()),
                    toml::Value::String(_) => {}
                    _ => whole = false,
                }
            }
            if !whole {
                keys.problems.push(format!("keys.{id} has an entry that is not text: it keeps the keys Cursio gives it"));
                continue;
            }
            keys.rows.insert(id, chords);
        }
        Ok(keys)
    }
}

/// How the change over the panes (the diff) puts the two versions of a file: one under the other, or side by side.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DiffView {
    #[default]
    Unified,
    Split,
}

impl DiffView {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            DiffView::Unified => "unified",
            DiffView::Split => "split",
        }
    }
}

/// Whether the Browser (the page that an agent drives with `cursio browser`) comes up by itself, as a tab.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BrowserPanel {
    /// A page that an agent opens makes a tab of the Browser behind the one in front (or is shown by the one that the window has), and a note over the panes says
    /// so, with a way to it. The keyboard stays where it was.
    #[default]
    Auto,
    /// Nothing opens by itself: the Browser is made when it is asked for (the palette's `New Browser tab`, the tile `Browser` of a new tab, a link of a Thread).
    Manual,
}

impl BrowserPanel {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            BrowserPanel::Auto => "auto",
            BrowserPanel::Manual => "manual",
        }
    }
}

/// What the person's own pages in the Browser are drawn by (`browser_view`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BrowserView {
    /// The system's own web view, a real view of the window with the person's logins kept between runs; a page that an agent opens is still shown as pictures. Where the system
    /// cannot do it the pictures are shown (`browser::native::model::resolve`).
    Native,
    /// Pictures of the page that the agent's browser draws, as the pane has always shown it.
    Mirror,
}

/// What the Browser's address field searches with when what is typed is no address (`browser_search`). Each is a search by `https` with the typed words as its one query
/// (`browser::stream::typed_address_with`): no account, no cookie and no page of this computer goes with them, and `cursio browser open` and an agent's browser tool never search.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SearchEngine {
    /// What the field always searched with.
    #[default]
    DuckDuckGo,
    Google,
    Bing,
    Brave,
}

impl SearchEngine {
    /// The four, in the order the settings list them.
    pub const ALL: [SearchEngine; 4] = [SearchEngine::DuckDuckGo, SearchEngine::Google, SearchEngine::Bing, SearchEngine::Brave];

    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            SearchEngine::DuckDuckGo => "duckduckgo",
            SearchEngine::Google => "google",
            SearchEngine::Bing => "bing",
            SearchEngine::Brave => "brave",
        }
    }

    /// The engine's name as the row of the settings says it: a name, the same in every language.
    pub fn name(self) -> &'static str {
        match self {
            SearchEngine::DuckDuckGo => "DuckDuckGo",
            SearchEngine::Google => "Google",
            SearchEngine::Bing => "Bing",
            SearchEngine::Brave => "Brave",
        }
    }

    /// The address of a search up to the words: the engine's own page and its query `q=`, which the words follow.
    pub fn address(self) -> &'static str {
        match self {
            SearchEngine::DuckDuckGo => "https://duckduckgo.com/?q=",
            SearchEngine::Google => "https://www.google.com/search?q=",
            SearchEngine::Bing => "https://www.bing.com/search?q=",
            SearchEngine::Brave => "https://search.brave.com/search?q=",
        }
    }
}

/// How far a page of the Browser is zoomed when it opens, in percent (`browser_zoom`): `100` is the page as it is, and the least and the most are the ends of the steps that a page's own
/// zoom goes by (`browser::native::model::ZOOM_STEPS`).
pub const BROWSER_ZOOM_DEFAULT: u32 = 100;
pub const BROWSER_ZOOM_LEAST: u32 = 50;
pub const BROWSER_ZOOM_MOST: u32 = 300;

/// Which plugins are enabled (`[plugins] enabled = ["id", ...]`) and which catalog indices
/// (`[plugins] catalogs = ["owner/repo", "/path/to/catalog"]`) are searched. A plugin that comes with the app is on
/// without being named; `disabled` names the ones that the person turned off (`plugin_included`).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PluginsConfig {
    pub enabled: Vec<String>,
    pub catalogs: Vec<String>,
    pub disabled: Vec<String>,
}

/// Per-plugin configuration in `[plugin.<id>]`: granted environment variable names (`env = [...]`),
/// whether the host watches `src/` and rebuilds on save (`watch = false` by default), and arbitrary
/// setting values passed to the plugin in `init` and `settings.get`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PluginEntryConfig {
    pub env: Vec<String>,
    pub settings: std::collections::BTreeMap<String, serde_json::Value>,
    pub watch: bool,
}

impl<'de> Deserialize<'de> for PluginEntryConfig {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let table = toml::Table::deserialize(deserializer)?;
        let mut entry = PluginEntryConfig::default();
        for (key, value) in table {
            if key == "env" {
                if let toml::Value::Array(items) = value {
                    for item in items {
                        if let toml::Value::String(name) = item {
                            let trimmed = name.trim();
                            if !trimmed.is_empty() && !entry.env.iter().any(|e| e == trimmed) {
                                entry.env.push(trimmed.to_string());
                            }
                        }
                    }
                }
            } else if key == "watch" {
                if let toml::Value::Boolean(b) = value {
                    entry.watch = b;
                }
            } else if let Ok(json_val) = serde_json::to_value(&value) {
                entry.settings.insert(key, json_val);
            }
        }
        Ok(entry)
    }
}

/// A value of the config file that is not what its key takes, as it was left out (`Config::parse_keeping_the_good_keys`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    /// The key, as the keys that lead to it are written: `theme`, `terminal.scrollback`, `machine[1].port`.
    pub key: String,
    /// Where the value begins in the file.
    pub line: usize,
    pub column: usize,
    /// What the reader of the file says is wrong with it.
    pub said: String,
}

/// How many values of one file are left out before the whole file is given up: each costs a pass over the file, and a file with that many
/// is not one with a slip in it.
const MOST_LEFT_OUT: usize = 64;

/// The end of the line that says a file is read with a value left out: `cursio doctor` does not add what it would say of a file that is not
/// used at all (`doctor::config_line`).
pub const REST_IS_USED: &str = "the rest of the file is used";

impl LeftOut {
    /// The values that were left out, in one line: the first with its place and what is wrong with it, the others by their keys and lines,
    /// and that the rest of the file is read.
    pub fn said_in_a_line(left_out: &[LeftOut]) -> String {
        let Some(first) = left_out.first() else { return String::new() };
        let mut said = format!("line {}, column {}: {} is left out, {}", first.line, first.column, first.key, first.said);
        if left_out.len() > 1 {
            let others: Vec<String> = left_out[1..].iter().take(3).map(|other| format!("{} at line {}", other.key, other.line)).collect();
            said.push_str(&format!("; also left out: {}", others.join(", ")));
            if left_out.len() > 4 {
                said.push_str(&format!(", and {} more", left_out.len() - 4));
            }
        }
        said.push_str("; ");
        said.push_str(REST_IS_USED);
        said
    }
}

/// The line and the column (counted in letters, from 1, as an editor counts them) of the byte `at` of `text`. The files of looks written by hand say their mistakes
/// the same way (`theme::custom`), and so does the editor of the config (`config_edit::mistake`). A column counted in bytes was twice what the editor shows for a line of Cyrillic.
/// A byte that is the middle of a letter is not a letter of its own, so a place that is not a boundary counts that letter once.
pub fn place_in(text: &str, at: usize) -> (usize, usize) {
    let before = &text.as_bytes()[..at.min(text.len())];
    let line = before.iter().filter(|byte| **byte == b'\n').count() + 1;
    let line_start = before.iter().rposition(|byte| *byte == b'\n').map_or(0, |end| end + 1);
    let column = before[line_start..].iter().filter(|byte| (**byte & 0xC0) != 0x80).count() + 1;
    (line, column)
}

/// What a person who wrote a path of Windows in a string in double quotes is told: the backslash begins an escape there (`\U` one of eight digits, `\m` none that exists), which is why
/// the file is not read, and the two ways to write the path. The other keys of the file are not kept for it: that is a design of its own (`parse_keeping_the_good_keys`).
const BACKSLASH_BEGINS_AN_ESCAPE: &str = "a backslash begins an escape in a string in double quotes: write the path in single quotes ('C:\\Users\\me'), or write each backslash twice (\"C:\\\\Users\\\\me\")";

/// The byte of the backslash that begins the escape that TOML could not read, where its mistake is one of the two of an escape that a path has (`\Users`: too few digits for the `\U`,
/// `\my`: no escape of that name), and none for any other mistake. TOML puts the mistake after the backslash (after the name of the escape and the digits that it had); the
/// backslash is the last one before that on the line. The escape that is a valid one (`\t` in `C:\temp`) is read as it is written, and is no mistake to tell.
fn backslash_that_begins_an_escape(text: &str, at: usize, words: &str) -> Option<usize> {
    if !words.starts_with("missing escaped value") && !words.starts_with("too few unicode value digits") {
        return None;
    }
    let before = text.get(..at)?;
    let backslash = before.rfind('\\')?;
    (!before[backslash..].contains('\n')).then_some(backslash)
}

/// The keys of the file whose values are paths, a folder or a file (a list of them for `project_roots`).
const PATH_KEYS: [&str; 4] = ["project_roots", "worktree_dir", "browser_path", "terminal.history_file"];

/// What a person is told whose path of Windows in a string in double quotes had a backslash that TOML read as an escape, and a good one: `\t`, `\n`, `\r`, `\b` and `\f` are escapes
/// that make a tab, a line end, a carriage return, a backspace and a form feed, and `"C:\temp"` is `C:`, a tab and `emp` (b2597). No path has one of them, so the value is left out and this
/// is what is said of it.
const BACKSLASH_MADE_A_CONTROL_CHARACTER: &str = "a backslash begins an escape in a string in double quotes, and \\t, \\n, \\r, \\b and \\f are escapes for a tab or a line end, which no path has: write the path in single quotes ('C:\\temp'), or write each backslash twice (\"C:\\\\temp\")";

/// Takes out of `table` the values of the keys of `PATH_KEYS` that hold a control character, and tells them in `left_out` as values that are left out, at the place where each begins. A
/// list of paths is left out whole, as any list is (`cut_out_of`).
fn cut_out_paths_with_control_characters(table: &mut toml::de::DeTable<'_>, text: &str, left_out: &mut Vec<LeftOut>) {
    let holds_one = |word: &str| word.chars().any(char::is_control);
    for dotted in PATH_KEYS {
        let (inside, key) = dotted.split_once('.').map_or((None, dotted), |(table, key)| (Some(table), key));
        let holder = match inside {
            None => Some(&mut *table),
            Some(name) => match table.get_mut(name).map(|value| value.get_mut()) {
                Some(toml::de::DeValue::Table(inner)) => Some(inner),
                _ => None,
            },
        };
        let Some(holder) = holder else { continue };
        let Some(value) = holder.get(key) else { continue };
        let control = match value.get_ref() {
            toml::de::DeValue::String(word) => holds_one(word),
            toml::de::DeValue::Array(items) => items.iter().any(|item| matches!(item.get_ref(), toml::de::DeValue::String(word) if holds_one(word))),
            _ => false,
        };
        if !control {
            continue;
        }
        let (line, column) = place_in(text, value.span().start);
        holder.remove(key);
        left_out.push(LeftOut { key: dotted.to_string(), line, column, said: BACKSLASH_MADE_A_CONTROL_CHARACTER.to_string() });
    }
}

/// Takes out of `table`, or out of what is in it, the innermost entry whose value holds the bytes `span` of the file, so that the entry is
/// read as not there: the table that holds a wrong value is kept, and the value is what goes. `keys` is given the keys that lead to the
/// entry. Returns where its value began, or None where no entry holds `span` (the mistake is not at a value). Every entry is looked into,
/// for the span of a table that is written with a header (`[terminal]`) is not the span of what stands under it.
fn cut_out(table: &mut toml::de::DeTable<'_>, span: &std::ops::Range<usize>, keys: &mut Vec<String>) -> Option<usize> {
    let names: Vec<String> = table.iter().map(|(name, _)| name.get_ref().to_string()).collect();
    for name in names {
        keys.push(name.clone());
        let Some(value) = table.get_mut(name.as_str()) else {
            keys.pop();
            continue;
        };
        let deeper = match value.get_mut() {
            toml::de::DeValue::Table(inner) => cut_out(inner, span, keys),
            toml::de::DeValue::Array(items) => cut_out_of(items, span, keys),
            _ => None,
        };
        if deeper.is_some() {
            return deeper;
        }
        let own = value.span();
        if own.start <= span.start && span.end <= own.end {
            table.remove(name.as_str());
            return Some(own.start);
        }
        keys.pop();
    }
    None
}

/// `cut_out` for an array. The tables of an array of tables (`[[machine]]`) are looked into one by one, and a table that lacks what it
/// needs, or has nothing in it that is the mistake, is taken out of the list and the others stay. A list of words or numbers is not
/// looked into: one word of it that is wrong costs the whole list at its key, never that word alone, for a list with a word gone is
/// another list (`["-p", 2222]` for ssh is not `["-p"]`).
fn cut_out_of(items: &mut toml::de::DeArray<'_>, span: &std::ops::Range<usize>, keys: &mut Vec<String>) -> Option<usize> {
    for at in 0..items.len() {
        let Some(item) = items.get_mut(at) else { continue };
        let toml::de::DeValue::Table(inner) = item.get_mut() else { continue };
        if let Some(last) = keys.last_mut() {
            last.push_str(&format!("[{at}]"));
        }
        if let Some(deeper) = cut_out(inner, span, keys) {
            return Some(deeper);
        }
        let own = item.span();
        if own.start <= span.start && span.end <= own.end {
            let kept = std::mem::replace(items, toml::de::DeArray::new());
            *items = kept.into_iter().enumerate().filter(|(ix, _)| *ix != at).map(|(_, item)| item).collect();
            return Some(own.start);
        }
        if let Some(last) = keys.last_mut() {
            let cut = last.rfind('[').unwrap_or(last.len());
            last.truncate(cut);
        }
    }
    None
}

/// The most letters (`char`s) that the person's own instructions may hold (`Config::custom_instructions`): the field of the settings keeps it, and what is read
/// from the file is cut at it, so that a file made by hand cannot make the first message of every agent as long as a book.
pub const CUSTOM_INSTRUCTIONS_MOST: usize = 4_000;

/// `text` as instructions: without the spaces at its two ends, and cut at the last whole letter within `CUSTOM_INSTRUCTIONS_MOST` (`graphemes::head`).
/// Nothing but spaces is no instructions: it is empty.
pub fn instructions_of(text: &str) -> String {
    crate::graphemes::head(text.trim(), CUSTOM_INSTRUCTIONS_MOST).trim_end().to_string()
}

/// The least and the most that `sidebar_text_size` takes, in points: a row of the sidebar keeps its height, and 15 is what a title and the line under it still stand in the tallest row with
/// (`sidebar_text.rs` sizes the rows, Settings steps between the two ends, and a file's number outside them is the nearest end).
pub const SIDEBAR_TEXT_LEAST: u32 = 11;
pub const SIDEBAR_TEXT_MOST: u32 = 15;

/// The most letters (`char`s) that the words of one of the two asks of the Changes view may hold when the Settings write them (`Pick::CommitAsk`, `Pick::PullRequestAsk`): a sentence for the line of an
/// agent, which a person reads before it is sent, and not a document. What a file says by hand is read as it is (`PromptsConfig`).
pub const ASK_WORDS_MOST: usize = 1_000;

/// `text` as the words of an ask: without the spaces at its two ends, and cut at the last whole letter within `ASK_WORDS_MOST` (`graphemes::head`). Nothing but spaces is no words: it is empty.
pub fn ask_words_of(text: &str) -> String {
    crate::graphemes::head(text.trim(), ASK_WORDS_MOST).trim_end().to_string()
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub theme: ThemeChoice,
    /// `auto`, `en` or `ru`: the language of the window's words (`i18n.rs`). `en` until the file says otherwise; it is read once, when Cursio starts.
    pub language: Language,
    /// Whether the desktop shows faintly through the window (macOS). The first form of what `interface_style` says: the two are kept equal
    /// (`Config::settled`), and a file that has only this one is read as the style it names. A file with neither key: `true` in a person's own window (`InterfaceStyle::UNTIL_SAID`).
    pub glass: bool,
    /// `horizontal` (a strip of tabs along the top, as it always was) or `vertical` (the sidebar). Not written, `TabsLayout::UNTIL_SAID` (`vertical`) in a person's own window and `horizontal`
    /// in a window that a script drives and in a unit test (`persons_own_window`); a file that says `horizontal` keeps the strip.
    pub tabs: TabsLayout,
    /// `plain` (a quiet tile and the logo in the text's colour, the same for every agent; what a file that says nothing gets) or `colour` (the logo in the agent's own colours on the same tile);
    /// `brand`, `tile` and `cards` are read as `colour`. What a person chose for a pane is always a coloured disc. A tab of several panes is a stack of cards in both looks.
    pub agent_icons: AgentIcons,
    /// Bot avatars keep their original colours unless muted (`plain`), independently of agent icons.
    pub bot_icons: AgentIcons,
    /// What a tab says of itself on the card it shows when it is rested on, and under its name in a list that was asked to say it: any of
    /// `branch`, `ports`, `pr` and `last` (the last thing its agent said). Without the key, the branch and the last message on the card and
    /// NOTHING under the name in the list of tabs (one line for every row, `build130_tab_list_one_list`): a person who names the key keeps the
    /// line (`list_facts`).
    pub tab_facts: crate::facts::Shown,
    /// Whether the file names `tab_facts`: only then does the list of tabs say it under a name. Not a key of the file.
    #[serde(skip)]
    pub tab_facts_named: bool,
    /// How big the interface is, in per cent (85 to 140, in steps of 5; a number between is taken to the nearest step).
    pub ui_scale: UiScale,
    /// `comfortable` or `compact`: how tall the rows of the lists are.
    pub density: Density,
    pub font: FontConfig,
    pub terminal: TerminalConfig,
    pub window: WindowConfig,
    pub hotkey: HotkeyConfig,
    pub menubar: MenubarConfig,
    pub notifications: NotificationConfig,
    pub voice: VoiceConfig,
    pub rail: RailConfig,
    pub region: RegionConfig,
    /// The key that takes a picture of the window in front (b2604).
    pub capture: CaptureConfig,
    pub tools: ToolsConfig,
    pub usage: UsageConfig,
    /// Added to the agents Cursio knows about.
    pub agents: Vec<AgentConfig>,
    /// Hide the built-in list and show only `agents`.
    pub builtin_agents: Option<bool>,
    /// Programs that are agents though Cursio does not know them by name: the
    /// rail follows them, as the ones it knows. The window adds one when it is
    /// asked to (Track as an Agent, in the palette, or the chip in a pane's
    /// header), or in the settings.
    pub agent_programs: Vec<String>,
    /// The agents that are started over ACP (`cursio acp`), by their names
    /// (`Cursor Agent`): Cursio then knows exactly how they stand, and the
    /// screen is its own. The others are started as they are, with their own
    /// screen. The settings turn one on or off, in Agents. Either way, the
    /// other form is a key away (Alt-Enter in the palette), and the agent in
    /// a pane can be switched to it.
    pub acp_agents: Vec<String>,
    /// The agents that are started in their own screen though Cursio would
    /// start them over ACP, as it does omp, which speaks it itself.
    pub own_screen_agents: Vec<String>,
    /// What the agent of a thread is given of Cursio's tools when the thread begins: `none`, `read`, `panes` or
    /// `all`. Not said, it follows the Tools page (`ChatTools::of(self.tools.set)`: `panes` by default). A thread
    /// that is running keeps what it began with. Read it through `chat_tools`.
    pub chat_tools: Option<ChatTools>,
    /// Whether a Thread tells its agent where it runs (`acp::system_paragraph`, b1544): `on` unless the file says `off`. It is a paragraph given as the
    /// system prompt of the session to the agents that take one (Claude Code and Codex) and read when a session begins or is gone back to.
    pub client_prompt: ClientPrompt,
    /// Whether a reply may draw a visual: a fenced block whose language is `visual` is one page of HTML that the agent drew (a chart, a mockup, a demo), shown in the
    /// Thread in a web view that has no network, no files, no clipboard and no way to start a program. Off unless the file says `true`: the block stays the code it was
    /// written as, and the agents that take a system prompt (Claude Code and Codex) are not told of it. A window whose build has no web view shows the source either way.
    pub draw_visuals: bool,
    /// Whether a Thread of Claude Code asks for a summary of each thought, so that its `Thought` rows have text (`acp::thinking_summaries`): the requests that begin a session say adaptive thinking with summaries. Off unless
    /// the file says `true`: nothing is asked, and Claude Code thinks as its own settings and its default say. Settings, Agents, Claude Code has the switch `Thinking summaries`. A person's own `MAX_THINKING_TOKENS` or
    /// `CLAUDE_CODE_THINKING_DISPLAY` stands over it.
    pub thinking_summaries: bool,
    /// Whether an agent that asks to go into a mode that lets it do no more than it may now (Claude Code's `EnterPlanMode`) is answered yes for the person, with a quiet line in the Thread
    /// that says so (`acp::mode_switch`). Off unless the file says `true`: the Thread asks, as it always did. What leaves planning, and any mode that would let the agent do more than it may now
    /// or that its card cannot name, is never answered for the person, whatever this says. Settings, Tools, More has the switch `Plan without asking`.
    pub agents_may_switch_mode: bool,
    /// Whether the empty Thread has a quiet line of tips under its field (b3395): one tip of Cursio at a time, in the faintest ink, changing by itself, with a cross that sends it
    /// away. On unless the file says `false`. A Thread that has said something, one that waits for its agent and one that has a state over it never have it, whatever this says.
    /// Settings, Agents, More has the switch `Show tips`, and the cross of the line writes this key off.
    pub show_tips: bool,
    /// Whether the head of a Thread says where it works (b3559): the folder and the branch, which are the door to the Branch view, and the dot of the pull request after them. On unless
    /// the file says `false`; off leaves the head's other words as they are. Settings, Agents, More has the switch `Status bar`.
    pub show_status_bar: bool,
    /// What the plus of the bar, the New Tab key, the first button of the window with no tab open and the first tab of a window with nothing
    /// saved open: `thread` (a new tab is the page of tiles that makes it a Thread of the agent chosen on it, or a Terminal; a split of a Thread opens the page too) or `terminal`
    /// (a new tab is a plain shell and there is no page). The other kind has its own key either way. Not said, `thread` (and `terminal` in a window that a script drives). Read it through `new_tab`.
    pub new_tab: Option<NewTabOpens>,
    /// Whether a Thread started where no project is (the home folder, or no folder) works in a folder of its own, made for it under the `scratch` folder of the data folder
    /// (`thread_scratch.rs`): the line `Turn into project` in the tab's menu makes it a project, and a Thread that is closed having said nothing takes its empty folder with it. Not said,
    /// on in a person's own window and off in a window that a script drives and in a unit test. Read it through `scratch_threads`. Settings, Agents, More has the switch `Scratch folder`.
    pub scratch_threads: Option<bool>,
    /// Whether the files of a project are kept as a checkpoint at the start and at the end of every turn of an agent in a pane
    /// (`cursio checkpoint`), so that what a turn did can be seen apart from what the person did, and taken back. Not said, a chat
    /// keeps them (within the limits below) and the hooks of an agent in a terminal do not: a hook reads the whole project while the agent
    /// waits for it. `true` is both, `false` is neither. Read it through `checkpoints_in_chats` and `checkpoints_in_hooks`.
    pub checkpoints: Option<bool>,
    /// A project with more files than this (50,000 when it is not said), or more megabytes in them (2048), is given no checkpoint.
    pub checkpoints_max_files: Option<usize>,
    pub checkpoints_max_mib: Option<u64>,
    /// The agents that are started as a terminal that speaks the Tern Surface Protocol (see `tsp`): omp then describes its
    /// screen and Cursio draws its Ask dialog itself. Off unless an agent is named here.
    pub tsp_agents: Vec<String>,
    /// Whether the document of a program that speaks that protocol is drawn by the window (`tsp_view`) and not written as plain
    /// text into the pane's screen. On unless it is turned off, and only for a pane that is started as a `tsp_agents` agent; the
    /// text is what an older window or server still shows.
    pub tsp_native: bool,
    /// Folders whose folders that have a git repository in them are the
    /// projects Cursio knows before they were worked in (`~` is the home
    /// folder). The settings add and take out one at a time.
    pub project_roots: Vec<String>,
    /// Other computers, one `[[machine]]` each. The settings add and take out
    /// the ones that are only a name and a place; the rest is for the file.
    #[serde(rename = "machine")]
    pub machines: Vec<MachineConfig>,
    /// The order the person left the computers in, by name: Settings, Computers writes it when a line is taken by hand to another place. A name that
    /// no computer has is passed over, and a computer that it does not name stands after the ones it names, in the order it was written in; the
    /// `[[machine]]` tables themselves are never moved in the file, and `machines` is read in this order (`machine_order::sorted`, `Config::settled`).
    pub machine_order: Vec<String>,
    /// Ports of those computers made ports of this one, one `[[forward]]` each (the settings add and take them out).
    #[serde(rename = "forward")]
    pub forwards: Vec<ForwardConfig>,
    /// Whether a program in a pane may put text on the clipboard with OSC 52: `write` (the default) or `off`, and only
    /// while that pane is the one the person is in. Reading the clipboard that way is never allowed.
    pub clipboard_osc52: ClipboardOsc52,
    /// Where a task (a git worktree with an agent in it: New Task, in the palette, or `cursio worktree new`) is made:
    /// `<this>/<project>/<task>`, `~` being the home folder. Left out, a task goes next to its project, in
    /// `<project>-worktrees/<task>`, so that a project that lives in a synced or watched folder is not made to watch
    /// the work of its tasks as its own.
    pub worktree_dir: Option<String>,
    /// What the branch of a new Task begins with (`worktree_branch_prefix`): `cursio/` while the file says nothing, what it says when it does, and `""` is the choice of no prefix (the
    /// branch is the Task's name alone). A branch that git would not take is told when the Task is made. Settings, Projects has the block `Branch prefix`; read it through
    /// `worktree::prefix_of`.
    pub worktree_branch_prefix: Option<String>,
    /// Whether a new task on macOS clones `.env` and heavy build/dependency caches (`target`, `node_modules`, `.venv`,
    /// `.next`) from the main worktree using APFS Copy-on-Write (`clonefile(2)` / `cp -cR`), falling back cleanly when
    /// across volumes or on another filesystem. Default `true` on macOS.
    pub worktree_cow: bool,
    /// A command that runs in a new Worktree once it is made (`worktree_made_command`), after the project's own setup when it has one: in the window's New worktree and in
    /// `cursio worktree new --setup`. None (the default) runs nothing; it is the person's own, and a file of a project can never say it. Settings, Projects has the same row.
    pub worktree_made_command: Option<String>,
    /// A command that runs in a Worktree just before it is taken away (`worktree_removed_command`), once the checks that could keep it have passed: in Archive task, in
    /// Remove worktree, in `cursio worktree archive`, and in the clean-up of merged Tasks and of what a cap takes away. None (the default) runs nothing. The Worktree goes whether it
    /// ends well or not. Settings, Projects has the same row.
    pub worktree_removed_command: Option<String>,
    /// How many days after its pull request is merged a Task's Worktree is cleaned away (`worktree_clean_days`, b872): `0` (the default) is
    /// off, and nothing is ever cleaned by itself. It cleans only what Archive Task calls safe (`worktree::clean`), only while a window of
    /// this Mac is open, and keeps the branch with its commits. Settings, Projects has the same switch and number; a project's own table may say another number
    /// (`config::project`).
    pub worktree_clean_days: u32,
    /// How many days a Task's Worktree may lie unused before it is cleaned away (`worktree_idle_days`, b1554): `0` (the default) is off. A Worktree is used when a commit, a checkout
    /// or a reset is made in it; it goes only where Archive Task would take it without asking, only while a window of this Mac is open and no tab is in it, and the branch stays with
    /// its commits (`worktree::idle`). Settings, Projects has the same switch and number; a project's own table may say another number (`config::project`).
    pub worktree_idle_days: u32,
    /// Whether the merge that a window makes (the sheet of a Task, the loop of a pull request) leaves the lines out of the message of the commit that name an agent as a co-author
    /// (`merge_drop_agent_line`, `Co-Authored-By: Claude <noreply@anthropic.com>`): `false` (the default) is the message as GitHub makes it of the commits. A line that names a person stays.
    /// Settings, Projects has the switch `Drop agent credit`; `cursio git pr merge` has no config and keeps the message as it is (`gitops::MergeAs`).
    pub merge_drop_agent_line: bool,
    /// The most Worktrees of Tasks that one Project keeps (`worktree_max_count`, b3715): `0` (the default) is no cap, and nothing is ever taken away by itself. Over it, the look that a
    /// window of this Mac makes every half hour takes away the Worktree that was used longest ago, and only where Archive Task would take it without asking (`worktree::cap`). Settings,
    /// Projects has a number for it, Off first.
    pub worktree_max_count: u32,
    /// The most room that all the Worktrees of Tasks take together, in gigabytes (`worktree_max_gb`, b3715): `0` (the default) is no cap; over it, the same look takes the same. Settings,
    /// Projects has a number for it, Off first.
    pub worktree_max_gb: u32,
    /// How many seconds the programs of a tab that was closed stay alive in the session server, in no window, so that `Reopen Closed Tab` brings back the same running programs
    /// (`closed_tab_keep_secs`): `CLOSED_TAB_KEEP_SECS` unless the file says otherwise, and no more than `MOST_CLOSED_TAB_KEEP_SECS`. `0` is the way it was before: closing a tab ends its programs
    /// at once and Reopen starts new ones. It is read at the close, by the window that closes the tab.
    pub closed_tab_keep_secs: u32,
    /// Whether a new Task starts with a Worktree (`task_worktree`: `ask` unless the file says otherwise, `always`, `never`; see `TaskWorktree`). Settings, Projects
    /// has the same row, beside the folder, the cloning and the clean-up that belong to it.
    pub task_worktree: TaskWorktree,
    /// The editor that "Open in Editor" (the palette, the Files panel, the head of a file that is read in the panel) opens a
    /// folder or a file in: `cursor`, `vscode`, `vscode-insiders`, `windsurf`, `zed`, `zed-preview`, `kiro`, `antigravity`, `vscodium`, `trae`, `positron`,
    /// `void`, `sublime`, `idea`, `webstorm`, `pycharm`, `goland`, `rustrover`, `clion`, `android-studio`, `nova`, `lapce`, `bbedit`, `textmate` or `xcode`, on this Mac or, for a project of another computer,
    /// over ssh (Cursor, VS Code, Windsurf and Zed). Left out, blank or `auto`, it is Auto: the editor that "Open in Editor" started last (Cursio keeps
    /// it in its layout file, not here), else the editor `$VISUAL` or `$EDITOR` names, else the first that is installed, Cursor and VS Code before Zed.
    /// A named editor that is not installed is Auto's, and the file is left as it is. What else the head of a file takes is still taken: the name of an
    /// app of the Mac (`CotEditor`), or a program of a terminal (`nvim`), which runs in a tab; then `$VISUAL`, `$EDITOR`, and the app the Mac has for the file.
    pub editor: Option<String>,
    /// The editor that a kind of file opens in, over the one above: `[editor_kinds]` with a key for each kind (`rust`, `python`, `script`, `go`, `jvm`, `swift`, `c`, `markdown`) and the word of an
    /// editor as `editor` has it. A kind that the table does not name, a folder, and a file that is of none of the kinds open in `editor`, as every file did; a kind whose editor is not installed
    /// opens in `editor` too. Settings, Projects has the fold `Editor for a kind of file`.
    pub editor_kinds: EditorKinds,
    /// Runs that start by themselves, one `[[schedule]]` each; the session server keeps them.
    #[serde(rename = "schedule")]
    pub schedules: Schedules,
    /// Commands that the person keeps for projects, one `[[service]]` each: the Services list of a pane shows them before what the folder's own
    /// files give.
    #[serde(rename = "service")]
    pub services: Services,
    /// A key that works from anywhere and goes to the agent that has waited for the user longest: modifiers and a key,
    /// joined by dashes, as for the window. Empty (the default) for none.
    pub next_waiting: String,
    /// Whether the rail's windows ask to be on every Space, which is what they do unless this says `false`
    /// (`rail_everywhere()` is the answer; the file's own word is kept so that a default is not written out).
    pub rail_everywhere: Option<bool>,
    /// Whether the Dock icon says how many agents ask for the user (the count of the queue of asks), which it does unless this says
    /// `false` (`dock_badge()` is the answer; the file's own word is kept so that a default is not written out).
    pub dock_badge: Option<bool>,
    /// What that number counts: `waiting` (the default, the asks) or `waiting_and_done`, which adds each tab whose agent finished or failed
    /// and that nobody has looked at since (`dock_badge_counts()` is the answer; the file's own word is kept so that a default is not
    /// written out).
    pub dock_badge_counts: Option<DockCounts>,
    /// Whether a Thread shows what the agent thought, as one line for each thought (the words are behind a press), which it does unless this
    /// says `false` (`show_thoughts()` is the answer; the file's own word is kept so that a default is not written out). Read as ever, never written by Settings since his A1163d: the one
    /// key `thread_calls` says it with the words `no-thinking` and `answers`, and wins over this where it has one of them.
    pub show_thoughts: Option<bool>,
    /// Whether a Thread says, in one quiet line, how the checks of a pull request that its agent opened or pushed to ended (`CI green on #37`, or
    /// `CI failing on #37` with a `Fix`), which it does unless this says `false` (`thread_ci_lines()` is the answer; the file's own word is kept
    /// so that a default is not written out).
    pub thread_ci_lines: Option<bool>,
    /// How the work of a turn is set in a Thread: `grouped` (a run of two or more thoughts or calls is one closed line while the agent works) or
    /// `every` (a row for each call, folded at the end of the turn), `diff-focus` (as `every`, with an edit open to its diff and no fold) or `detailed` (as `diff-focus`, with a command open to what it
    /// printed). Not said, `grouped` (and `every` in a window that a script drives). Read it through `thread_calls`. It is also the one key of what a Thread shows of the agent's work (his A1163d): `quiet`,
    /// `no-thinking` and `answers` say which calls and thoughts have rows (see `ThreadCalls`), and Settings writes this key alone, taking `show_thoughts` and `hide_calls` out of the file.
    pub thread_calls: Option<ThreadCalls>,
    /// Which calls a Thread leaves out of its rows: `none` (every call has a row), `worked` (the calls that ended well have none), `all` (none has, but a
    /// call that failed or that asks) or `answers` (as `all`, and the thoughts have none either). Not said, `none`. Read it through `hide_calls`. Read as ever, never written by Settings since
    /// his A1163d: `thread_calls` says it with `quiet` and `answers`, and wins over this where it has one of those words.
    pub hide_calls: Option<HideCalls>,
    /// Read and ignored: a message that is sent goes to the end of the Thread like every other, and the switch `New message at the top` that this key was is gone. A file
    /// that still has the key is not wrong.
    pub new_page: Option<bool>,
    /// Which key sends a message from the field of a Thread: `return` (not said: Return sends, Shift and Return begin another line) or `command-return` (Command and
    /// Return sends, Return begins another line). Read it through `send_with()`; the file's own word is kept so that a default is not written out.
    pub send_with: Option<SendWith>,
    /// What the key that sends does while the agent works: `queue` (not said: the message waits for the turn to end) or `steer` (it goes into the turn at once, where
    /// the agent takes it). Read it through `send_while_working()`; the file's own word is kept so that a default is not written out.
    pub send_while_working: Option<SendWhileWorking>,
    /// What `Send now` on a message that waits does while the agent works: `interrupt` (not said: the turn is stopped and the message goes first) or `steer` (it goes into the
    /// turn where the agent takes a message in). Read it through `queue_send_now()`; the file's own word is kept so that a default is not written out.
    pub queue_send_now: Option<QueueSendNow>,
    /// How wide the column of a Thread is at most: `narrow`, `normal` (not said: 780 points, as it has always been) or `wide` (no cap). Read it through `thread_width()`;
    /// the file's own word is kept so that a default is not written out.
    pub thread_width: Option<ThreadWidth>,
    /// Whether long lines of code and of a diff wrap to the next line, which they do not unless this says `true` (they scroll along; what a command printed always wraps).
    /// Read it through `wrap_code()`; the file's own word is kept so that a default is not written out.
    pub wrap_code: Option<bool>,
    /// How big the agent's words are in a Thread, apart from the window: `small`, `normal` (not said: 15 points, as it has always been) or `large`. Read it through `thread_text()`; the file's
    /// own word is kept so that a default is not written out.
    pub thread_text: Option<ThreadText>,
    /// Whether the empty field of a Thread that is at rest offers the grey prediction of the next message, which the agent gives after a turn (`Tab` takes it): it does, unless this says
    /// `false`. Read it through `suggest_next()`; the file's own word is kept so that a default is not written out.
    pub suggest_next: Option<bool>,
    /// Whether the card with the message that an answer is for sticks to the top of a Thread while the answer is read: it does, unless this says `false`. Read it through `sticky_prompt()`; the
    /// file's own word is kept so that a default is not written out.
    pub sticky_prompt: Option<bool>,
    /// Whether the drawer with the agent's to-dos sticks to the top of a Thread: it does, unless this says `false`, and then the list is drawn nowhere. Read it through `sticky_todos()`; the
    /// file's own word is kept so that a default is not written out.
    pub sticky_todos: Option<bool>,
    /// Whether a Thread shows the card of the windows that the agent looks at while it works with a computer (the pictures its own calls bring): it does, unless this says `false`, and then no
    /// card is drawn and the rows of the calls show their pictures as before. Read it through `computer_card()`; the file's own word is kept so that a default is not written out.
    pub computer_card: Option<bool>,
    /// Whether the field of a Thread has the spell check: a line under the words that the system's own dictionary calls wrong (the languages that were chosen in the system). It has none
    /// unless this says `true`. The menu of the right button offers the right word for the word under the caret whatever this says. Read it through `spell_check()`; the file's own word is
    /// kept so that a default is not written out.
    pub spell_check: Option<bool>,
    /// The models that were starred in a Thread's list of models, for each agent (`[model_stars]`, by the agent's key: `claude`, `codex` ...), as the
    /// values that the agent gave the models, in the order they were starred. A starred model stands first in its group of the list. An agent that
    /// has none has no key (the last star taken off takes it out), and a value that the agent no longer lists marks nothing (`stars_of`).
    #[serde(default)]
    pub model_stars: std::collections::BTreeMap<String, Vec<String>>,
    /// The models that a Thread's list of models leaves out, for each agent (`[model_hidden]`, by the agent's key: `claude`, `codex` ...), as the values that the agent gave the
    /// models. The model in use is always in the list. An agent that has none has no key, and a value that the agent does not list hides nothing (`hidden_of`).
    #[serde(default)]
    pub model_hidden: std::collections::BTreeMap<String, Vec<String>>,
    /// The program, with its flags, that starts each built-in agent where it is not the one that Cursio would find (`[agent_program]`, by the agent's key: `claude`, `gemini` ...): one line,
    /// as it is typed in a shell with nothing of a shell in it, `/opt/tools/gemini --experimental-acp`. The whole line is what starts the agent, in place of the card's own, so a
    /// program off the `PATH` starts. An agent with no key starts as it always did (`program_of`), and a line that is not a program and its words is not used, which the page of the agent says
    /// (`catalogue::program_words`).
    #[serde(default)]
    pub agent_program: std::collections::BTreeMap<String, String>,
    /// The model that writes the small jobs of each agent (`[small_job_model]`, by the agent's key): the words of a commit and of a pull request that
    /// `Write it for me` asks for. An agent with no key keeps the way it was, which is the model that the Thread started with (`small_job_model_of`).
    #[serde(default)]
    pub small_job_model: std::collections::BTreeMap<String, String>,
    /// Whether a Thread sends a turn again by itself when the service failed it (it was overloaded, the connection dropped) before the agent
    /// said or did anything, which it does unless this says `false` (`retry_failed_turns()` is the answer; the file's own word is kept so that
    /// a default is not written out).
    pub retry_failed_turns: Option<bool>,
    /// Whether the window starts the adapter of an agent that is slow to answer `initialize` (Claude Code, OpenCode) while that agent's own screen is quiet (an agent whose card
    /// says `warm_on_screen`, OpenCode, from the moment its screen is up), so that the next switch to its Thread does not wait for it (`warm_adapters()` is the answer: on unless
    /// this says `false`; the file's own word is kept so that a default is not written out). It has no row in the window: a person who does not want a process held says so here.
    pub warm_adapters: Option<bool>,
    /// How long a Thread is quiet before its agent is let go of (`off`, `10m` or `30m`, which it is when this is not said): `thread_sleep()` is the
    /// answer; the file's own word is kept so that a default is not written out.
    pub thread_sleep: Option<ThreadSleep>,
    /// What goes along when a Thread is switched to another agent, where nothing was chosen on the switch of the hand-off door for that Thread:
    /// `everything` (not said), `summary` or `plan`. Read it through `switch_carries()`; the file's own word is kept so that a default is not written out.
    pub switch_carries: Option<SwitchCarries>,
    /// `unified` (the default) or `split`: how the change over the panes shows a file's two versions. The head of the change
    /// switches it and the file remembers it.
    pub diff_view: DiffView,
    /// Read and ignored: the change over the panes is drawn by Cursio's own rows, side by side too (`diff_view`), and the prototype that drew it with the kit's viewer, which
    /// this key turned on, is gone. A file that still has the key is not wrong.
    pub diff_kit: bool,
    /// `auto` (the default) or `manual`: whether a tab of the Browser comes up by itself when an agent opens a page with
    /// `cursio browser open`. `auto` never takes the keyboard (the tab is behind the one in front, and a note says so); `manual` opens nothing by itself.
    pub browser_panel: BrowserPanel,
    /// The browser that agents use, when the person has chosen one: the program of a Chromium, or on a Mac its `.app`, as the card in Settings
    /// (Tools, Browser) writes it with `Choose a browser` and takes out with `Use the one Cursio finds`. It is looked at before `CURSIO_BROWSER` and
    /// before the places a browser is looked for, and one that is chosen and is not there is told, not passed over. Not said, Cursio looks for one.
    pub browser_path: Option<String>,
    /// What the address field of the Browser searches with when what is typed is no address (`browser_search`, `SearchEngine`): `duckduckgo` unless the file says `google`, `bing` or
    /// `brave`. The command and an agent's browser tool never search. Settings, Tools, Browser has the row `Search engine`.
    pub browser_search: SearchEngine,
    /// How far, in percent, a page of the Browser's native pages is zoomed when it opens (`browser_zoom`): `100` (the page as it is) unless the file says another, held to 50 and 300. A tab
    /// that is open keeps the zoom it has, and `Actual size` of a page goes back to this one. Settings, Tools, Browser has the row `Default zoom`.
    pub browser_zoom: u32,
    /// Agents of the user's own that speak the Agent Client Protocol, one `[[acp_agent]]` each; the catalogue (Settings, Agents)
    /// lists them with the ones Cursio knows.
    #[serde(rename = "acp_agent")]
    pub own_acp: Vec<AcpAgentConfig>,
    /// Ways to start an agent that have a name, one `[[profile]]` each (build150 t2): the `+` menu lists them and a Manager starts a helper by one.
    #[serde(rename = "profile")]
    pub profiles: Vec<ProfileConfig>,
    /// The words that dictation heard and the words to type in their place, for one project or for all of them, one `[[voice_term]]` each (`voice_terms`). What is
    /// kept is what `settle` leaves of the file: no entry that `voice_terms::admit` would refuse.
    #[serde(rename = "voice_term")]
    pub voice_terms: Vec<VoiceTerm>,
    /// The agent that New Chat starts: its name, or its id in the catalogue. Left out, it is the first that is ready. A new Thread takes the agent used last in its
    /// project (or folder) first, then the one used last anywhere, and only then this one (`workspace::agent_switch::agent_for_new_thread`).
    pub default_chat_agent: Option<String>,
    /// The name of a `[[profile]]` that a new Thread starts with: its agent and its model, effort and mode, in place of the agent that the last Thread used (the
    /// row `New Thread starts with` of Settings, Agents under Profiles writes it). Left out, a new Thread is as it was; a name that no profile has is left out too,
    /// and a profile that cannot be started from here (its agent is not installed) is told, and the agent that a new Thread would take starts
    /// (`workspace::agent_switch::default_profile_start`).
    pub default_profile: Option<String>,
    /// Whether every bar of a plan's limits says how much is LEFT (`58% left`, the bar as full as what is left) and not how much is used (b2780; the row `Show what's left` of Settings,
    /// Agents). Off: the bars say what is used, as they always did. The windows that are told, when they reset and the levels that colour a bar go by what is used either way.
    pub limits_left: bool,
    /// Whether a window of a plan that is 80 per cent used is said once in the Thread of its agent, before the limit is hit (b2780; the row `Limit warning` of Settings,
    /// Notifications). One plain line for each window of the limit: the next five hours are a window of their own. On unless the file says off: it is a line in a Thread that the person
    /// is looking at, and it makes no sound and no banner.
    pub limit_near: bool,
    /// Whether closing a tab or a pane asks first where something runs in it: an agent that works or waits for an answer, a program in front of a shell (a build, a server, an editor; a
    /// shell at its prompt, an agent's own idle screen and a pane whose program ended are not one), or a command that the agent of a Thread left going. The card says what runs and offers
    /// `Stop and close` and, where the session server can keep it for a while, `Close and keep running`; the same press again, once the question could be read, closes the way that loses the least
    /// (the row `Ask before closing` of Settings, General, and the line `Don't ask again` of the card). On unless the file says off: closing a tab ended work with no word. Off: the close
    /// is made at once and the line at the foot says what became of what ran. A pinned tab asks whatever this says.
    pub ask_before_close_running: bool,
    /// Whether taking the pin off a tab asks first, the same press again being the answer (the row `Ask before unpinning` of Settings, General). Off unless the file says on.
    pub ask_before_unpin: bool,
    /// Whether Archive on a row of the Sessions panel asks first, the same press again putting the session away (the row `Ask before archiving` of Settings, General). Off
    /// unless the file says on: archiving says so afterwards, with an Undo.
    pub ask_before_archive: bool,
    /// Whether the foot of the tab list holds one quiet line of limits for each agent that is switched on and has told its plan (b2837; the row `Limits under tabs` of Settings, Agents
    /// and the limits): the agent's mark, a thin meter and the two windows that press most. Numbers only: where an agent has told nothing (not read yet, a sign-in) its Thread says so under the
    /// field, and its card in Settings. Nothing stands there for an agent that told nothing. Off, the line under the field of a Thread says the plan of its own agent instead. On unless the file says off.
    pub limits_in_list: bool,
    /// Whether a Thread that has been quiet for a while and holds a large part of what its agent can read offers to compact it, once for each time it goes quiet (b2837; the row `Offer to compact a
    /// quiet Thread` of Settings, Agents, under More): one card over the field with `Compact` and `Not now`. Nothing is sent until `Compact` is pressed. On unless the file says off.
    pub offer_compact: bool,
    /// Limits on subagent orchestration (`[orchestration]`).
    pub orchestration: OrchestrationConfig,
    /// What a plain click on the icon in the menu bar opens: `bar` (the default: the quick-entry bar, and the menu on the right
    /// click) or `menu` (both clicks open the menu).
    pub menubar_click: MenubarClick,
    /// The quick-entry bar's own settings.
    pub quick_entry: QuickEntryConfig,
    /// The quick terminal's own settings (`[quick_terminal]`): a terminal in a panel over any app.
    pub quick_terminal: QuickTerminalConfig,
    /// Which plugins are enabled (`[plugins] enabled = ["id", ...]`).
    pub plugins: PluginsConfig,
    /// Per-plugin configuration (`[plugin.<id>]`).
    #[serde(default)]
    pub plugin: std::collections::BTreeMap<String, PluginEntryConfig>,
    /// Whether agents that were running in the panes are resumed in their sessions when Cursio opens with a new session server.
    pub resume_agents: bool,
    /// Whether a switch of the agent in a Thread says the pointer to the hand-off brief to the new agent at once (`fix176_thread_across_agents`, t7). Off:
    /// where the last turn ended well and nothing waits in the field, the Thread shows the note and the card of the switch, the field is ready, and the
    /// pointer goes as the first part of the person's next message; a turn that was cut (a limit, an error, a stop) and words that were typed keep the old
    /// way. On brings the old way back for every switch.
    pub handoff_starts_at_once: bool,
    /// Whether Cursio's `SessionStart` hook tells an agent that starts inside a Cursio pane where it is and what it can do.
    pub tell_agents: bool,
    /// Whether the note at the start of a session, and the built-in skill, ask an agent to name its own tab (`cursio name`: two to four
    /// lowercase words joined by hyphens) while it handles the first request that names the work. Off unless the person turns it on
    /// (`build105`); a name that a person typed in the strip is never replaced either way (`workspace/tab_naming.rs`).
    pub agents_name_tabs: bool,
    /// The five lines of the note that `tell_agents` lets the hook say, each a key of the file only (`build105`, t4; the settings have one switch for the note): what the agent is told of
    /// where it is, of when and how to act, of plugins, of pictures in a question, and of the mark on another agent's text. All on is the note
    /// as it always was; one off takes only its line out of the note (`note_kept`, `hint::note_of`).
    pub tell_where: bool,
    pub tell_act: bool,
    pub tell_plugins: bool,
    pub tell_pictures: bool,
    pub tell_sender: bool,
    /// The words of the asks of the Changes view (`[prompts]`).
    pub prompts: PromptsConfig,
    /// Whether the file still has old `[[rig]]` tables that are now ignored.
    #[serde(skip)]
    pub legacy_rig_tables: usize,
    /// Whether an agent may bring a tab to the front of the window (`cursio tab go`, `cursio tab new --focus`, `cursio open --focus`, the tools `tab_go`
    /// and `tab_open` and `open` with `focus`). Off unless the person turns it on: a tab that an agent opens is then behind the one in front,
    /// and the window says so with a note that has a Go button. A flat key because `agents` is the list `[[agents]]` of the person's
    /// own agents, which a table `[agents]` cannot also be.
    pub agents_may_focus: bool,
    /// Whether a Thread that stopped at its agent's limit says `continue` to itself when the limit resets (`build137`, t3): only where the
    /// reset is certain (the agent's own words, `limit_resume.rs`), and only for an agent that asks before it acts or may only change files.
    /// Off unless the person turns it on: it is a message that nobody typed. A flat key, as `agents_may_focus` is, because the page that holds
    /// its switch tells of limits (`[notifications] limit_reset`) and this does not need banners.
    pub limit_go_on: bool,
    /// Whether OpenCode, omp and Pi, which have no fence of their own, are started inside one on a Mac (b1702; the row `Fence agents` of Settings, Agents, under More): the
    /// program and everything it starts can write only in the project, the git folder of its Worktree, its own folders and the temporary folders, and cannot read `~/.ssh` and the
    /// other folders of keys; the network is not touched (`fence.rs`). Off unless the person turns it on, and read by the computer that starts the agent: a Computer that is not a Mac never
    /// fences. A flat key, as `agents_may_focus` is, because `agents` is the list `[[agents]]` of the person's own agents, which a table `[agents]` cannot also be.
    pub fence_agents: bool,
    /// The master switch of remote control (`build105`, t6): whether a program in a pane may reach into the window at all. On (the default) each
    /// cap stands as the person set it. Off shuts the three together, whatever the file says of them: no agent may bring a tab to the front
    /// (`agents_may_focus`), none may start agents (`[orchestration] enabled`), and the agent of a Thread is given none of Cursio's tools
    /// (`chat_tools()` reads `none`; `[tools] set` keeps the person's own word). `settled` shuts the first two where the file is read, so the
    /// window, the server and the command line each see them shut and refuse in the words they use when the cap itself is off; the file's
    /// own words are never written over, so turning this back on gives every cap back as it was set.
    pub remote_control: bool,
    /// Whether Cursio asks GitHub, once a day when it starts, which version of itself is the newest, and the place of each agent that is
    /// installed which version of that agent is (`update_check.rs`, `update_check/agents.rs`), which it does unless this says `false`
    /// (`check_updates()` is the answer; the file's own word is kept so that a default is not written out).
    pub check_updates: Option<bool>,
    /// Whether a newer Cursio that the check found is downloaded in the background, checked against its checksum and kept in Cursio's own folder for the
    /// person to open (`downloads()` is the answer: on unless this says `false`, and only while `check_updates` is on; the file's own word is kept so that
    /// a default is not written out). The download itself opens, installs and replaces nothing (`update_check/download.rs`): on a PC the person's press of `Update` on the card
    /// opens the file beside the build that runs, and only a press of `Restart to update` starts the new one, unless `install_updates` is on, which it is unless the file says `false` (`workspace/update_window.rs`).
    pub download_updates: Option<bool>,
    /// Whether an update that was downloaded and checked goes on by itself (`install_updates`, b3517; Rex Beta's `Install updates automatically`): on unless the file says `false`. A file that has no such key has it
    /// on, and a person who wrote `false` keeps it off: the window never writes the key over their word. Only a build that runs from the
    /// folders of its setup (Windows) or from an app it may replace (a Mac, `mac_install`) can bring a new version in and start it; any other build ignores the key and Settings has no row for it there. On, the file that is whole is opened beside the
    /// build that runs and the new program is asked who it is with no press of `Update`, and when the new build speaks the language of the panes that run and the window cannot be seen (minimized, hidden or behind
    /// every other window), it is made current and started and this window ends as `Quit` ends it, so the panes and the agents in them keep running. It waits for a quiet moment, so that it never cuts a turn in half:
    /// while a turn runs, an agent asks for an answer, a command of an agent runs, a message waits in a queue, or the person pressed a key or clicked in the last three minutes, nothing is started (`workspace/update_window.rs`,
    /// `Busy`). A build that would end the panes still asks first, and an update that stopped waits for the person's press (`Auto`). Settings, Updates, More has the row `Update automatically`, and this is its last step.
    pub install_updates: bool,
    /// Whether `Update` on the row of an agent presses Return for the person (`agent_update_return()` is the answer: off unless this says `true`; the file's
    /// own word is kept so that a default is not written out). Off, Update only TYPES the agent's own update line into a new tab and the person runs it.
    /// On, the window presses Return after the line, but only in the new tab that it has just brought to the front, only for an agent whose card has
    /// a known update line made of plain words, and never where the tab cannot be seen (`workspace/agent_update.rs`).
    pub agent_update_return: Option<bool>,
    /// Which releases the check of Cursio's own version reads: `stable` (the default, never written) is the release that GitHub calls the latest, `preview`
    /// also takes a version that is marked as a pre-release (`update_channel()` is the answer; `update_check/feed.rs`).
    pub update_channel: Option<UpdateChannel>,
    /// Whether the window moves less than it would: `auto` (the default) follows System Settings, Accessibility, Display, Reduce motion;
    /// `on` and `off` are Cursio's own word over the system's (`access.rs`). Less motion keeps what only fades and drops what travels: a card comes up clear and does not rise, and a
    /// busy mark pulses slowly where it stands (`widgets::fades`, `widgets/quiet.rs`). Read, never written by Settings (his A1163d: `animation_style` is the one row of motion).
    pub reduce_motion: ReduceMotion,
    /// How the panes, the line round the pane that has the keyboard and the list of tabs move (`animation_style`): `snappy` (the default, the way they always moved), `natural`
    /// (a little slower, with a slight swing past the end) or `off` (at once). `reduce_motion` is stronger than all three.
    pub animation_style: AnimationStyle,
    /// Which artwork of the app's icon the Dock shows on a Mac (`app_icon_art`): `auto` (the default) is the one for the Mac's look, `light` and `dark` are that artwork whatever the look is, and `ember`, `moss` and `slate` are the creature on a plate of that colour.
    pub app_icon_art: AppIconArt,
    /// Secure Keyboard Entry (macOS): while the window is in front, no other program can read what is typed into it. On here means on for as
    /// long as the window is in front, as the item of Terminal's menu is; off (the default) leaves it to `auto_secure_input` (`secure_input.rs`).
    pub secure_keyboard_entry: bool,
    /// Whether it turns on by itself while the pane in front waits for a password (a program that has switched the pane's echo off and
    /// reads a line), and off when the line is done. On unless the file says `false`; `secure_keyboard_entry` keeps it on for good.
    pub auto_secure_input: bool,
    /// Whether the pane in front says that it is protected with a small lock in its corner. Only the lock: turning it off changes nothing
    /// about when secure input is on. A key of the file alone, there is no switch for it in Settings.
    pub secure_input_indication: bool,
    /// Whether the window hides what a screen share would show of the person: an email address in a tab's name, and the name of a model that is his own (the chip of a Thread, the line
    /// under its name in the lists). Nothing that is kept changes. Off until the file says otherwise (`privacy.rs`).
    pub hide_private: bool,
    /// How many megabytes the index of the words said in the Threads may take (`session_index`), which is what lets the one search find a
    /// message by what it says (`search_threads_mb()` is the answer; the file's own word is kept so that a default is not written out).
    /// `0` is off: no index is built and the one that was is taken away.
    pub search_threads_mb: Option<u32>,
    /// The most Threads that may work at once on this computer (`max_working_threads()` is the answer; the file's own word is kept so that no limit is not written
    /// out). A message that comes while that many work waits in its Thread's queue and goes when one stops (`acp/engine/room.rs`). `0`, or no key, is no limit.
    pub max_working_threads: Option<u32>,
    /// What a Task may cost, in dollars, for the agents that say what their turns cost (`task_budget()` is the answer; the file's own word is kept so that no budget is not written out).
    /// When a Task has cost that much its agent is stopped and its Thread sends nothing more until the person adds to the budget (`task_budget.rs`). `0`, or no key, is no budget.
    pub task_budget: Option<u32>,
    /// Whether the Mac may go to sleep by itself while an agent works in the window (`keep_awake`: `off` unless the file says
    /// `while_working`). The window's own hold is `workspace/awake.rs`; Settings, General has the choice.
    pub keep_awake: KeepAwake,
    /// What may differ for one project (`[projects."/path/to/folder"]`, `config/project.rs`; `for_folder` is what the places of the
    /// window read). It is read from the text of the file by itself, key by key, so that a table that is wrong is told and never takes
    /// the rest of the file down as a wrong word in a typed key does.
    #[serde(skip)]
    pub projects: project::Projects,
    /// What a person changed about the keys (`[keys]`): the chords of each command that the file names. A command it does not name keeps the
    /// chords Cursio gives it, so a file with no `[keys]` is today's keys exactly.
    pub keys: KeysConfig,
    /// The key that opens a chain of two, as tmux's `Ctrl+B` does (`keymap_prefix = "ctrl-b"`): after it, the next key within a second and a
    /// half runs a command (`keymap/chains.rs`, `keymap/listen.rs`). Not said, chains are off and no key changes. `Config::parse` copies it to `keys.prefix`.
    pub keymap_prefix: Option<String>,
    /// Whether the card that lists what the next key does stands at the foot of the panes while a prefix (`keymap_prefix`) or the first chord of a
    /// sequence (`cmd-k>cmd-s`) is waited for (`workspace/chain_hint.rs`). On unless the file says `false`. Off draws no card and changes nothing
    /// else: the wait is the same and the next key still runs its command. Settings, Keyboard has the switch `Key sequence hints`.
    pub chain_hints: bool,
    /// Whether the one search opens with the words that were in it the last time it was put away, selected so that the first letter typed takes their place (`palette_keeps_text`, b3632; Cursor's
    /// `preserveInput`). Off unless the file says `true`: the palette opens empty, as it always did. What is kept stays in the window's memory and is never written to a file. Settings, Keyboard has the
    /// switch `Keep palette text`.
    pub palette_keeps_text: bool,
    /// Whether the one search also lists the panes of a tab that has several, a row for each, to go straight to one (`palette_panes`; Rex Beta lists every session, block and reporting process in one place).
    /// Off unless the file says `true`: the palette lists the tabs and their projects only, as it always did. Settings, Keyboard has the switch `Panes in palette`.
    pub palette_panes: bool,
    /// With `theme = "auto"`, the look worn while the system is light, and the one worn while it is dark: the id of a named look, as
    /// `theme` says it. The window follows the system between the two while it is open; a side not said (or an id that is no scheme) is
    /// Cursio's own for it, so with neither said it follows between Cursio's own two. A named `theme` ignores both.
    #[serde(deserialize_with = "theme_side")]
    pub theme_light: ThemeChoice,
    #[serde(deserialize_with = "theme_side")]
    pub theme_dark: ThemeChoice,
    /// The program that a NEW Terminal pane runs in place of the login shell, with its words: split as a shell splits them and started with no
    /// shell to read them (`terminal_command.rs`). Empty is the login shell. Only New Terminal, the Terminal line of the plus menu, the Terminal
    /// button of the window with no tab, and New Tab and the first tab of a window with none to restore where `new_tab` says `terminal`, ask for it.
    pub terminal_command: String,
    /// What this Mac is called in the list of tabs and on the Computers page of Settings (Rex's `Name this Mac`; `build132_rex_small_parity` t2, b649).
    /// Empty is `This Mac`, as it always was. It is a person's text, kept as it is; what is shown is made of it where it is shown
    /// (`sidebar::this_mac_label`: one line, trimmed, cut by whole letters). A computer that was added keeps the name it was given, and a window
    /// with one computer shows no heading at all.
    pub this_mac_name: String,
    /// The person's own instructions to every agent (b2751): one text of at most `CUSTOM_INSTRUCTIONS_MOST` letters, added to what a Thread's agent is told
    /// of itself (`acp::system_paragraph`): with the instructions that Claude Code and Codex are given, and as a note with the first message for every
    /// other agent. Empty adds nothing. It is a person's text, kept as it is; what is sent is made of it where it is sent (`Config::custom_instructions_text`).
    pub custom_instructions: String,
    /// `comfortable` or `compact`: how tall the head of a pane is and how much room it keeps round its pieces (`design::pane_head`).
    pub pane_style: PaneStyle,
    /// The family that the words of the window are drawn in (the menus, the lists, the tabs and the settings): empty, which is what the window has always had, is the system's own. The text of a pane
    /// and the code of a Thread have their own (`font.family`, `font.code_family`). A family that this computer does not have is drawn in the text system's own (`theme::set_window_font`).
    pub ui_font: String,
    /// `always`, `hover` or `hidden`: when the head of a pane is drawn (`workspace/pane_head_shows.rs`; Rex Beta's `paneHeaderVisibility`). `hover` is the head as it always was.
    pub pane_head: PaneHeadShows,
    /// Whether the buttons of a pane's head stay in sight, faint, while the pointer is elsewhere (`pane_buttons_at_rest`, b3452; Rex Beta draws them so). Off, the window as it always was:
    /// they are clear until the pointer is on the head. It does nothing where `pane_head` is `hidden` (a head that is not drawn has none) or `always` (they are whole then).
    pub pane_buttons_at_rest: bool,
    /// `normal` or `higher`: how far the words of the window stand from what is behind them (`theme::text_contrast`; the window's side is `workspace::look`).
    pub text_contrast: TextContrast,
    /// Whether the colours of the look the window wears are on the surfaces of the window itself (`tint_with_theme`, b3480; Rex Beta has a switch of the same name): on unless the file says off,
    /// as it always was. Off, the ground, the bar, the list at the side and what floats stay Cursio's own colours of the same light or dark, under panes that wear the look
    /// (`theme::neutral_chrome`; the window's side is `workspace::look`).
    pub tint_with_theme: bool,
    /// `system` or `antialiased`: how a Mac draws pale text on a dark ground, from the next start (`font_smoothing::apply`; b2899). `system` is as it always was.
    pub font_smoothing: FontSmoothing,
    /// `standard`, `colour_blind` or `high_contrast`: the colours that a change is drawn in (`theme::diff_colours`; the window's side is `workspace::look`).
    pub diff_colours: DiffColours,
    /// Whether the panes of a tab are made even whenever one opens or closes (`autobalance_panes`: off unless the file says on). Off, only
    /// Equalize panes (⌃⌘=) does it. The window's side is `workspace/autobalance.rs`; Settings, Terminal has the switch.
    pub autobalance_panes: bool,
    /// Which part of a pane that does not have the keyboard fades (`fade_inactive`: `both` unless the file says `none`, `surface` or `content`). The
    /// window's side is `workspace/pane_fade.rs`; Settings, Terminal has the row.
    pub fade_inactive: FadeInactive,
    /// How much of a faded pane is taken away (`fade_amount`, 0.1 to 0.8, 0.3 unless the file says); a number outside that is held to it.
    pub fade_amount: f32,
    /// Whether every pane fades while the window is not in front (`fade_window_inactive`: off unless the file says on).
    pub fade_window_inactive: bool,
    /// The colour of the line round the pane that has the keyboard (`focus_border_color`): `default` is the faint line of the theme that has always been there;
    /// `accent` and `text` are the theme's; `red`, `green`, `yellow`, `blue`, `magenta` and `cyan` are of the colour scheme's own palette.
    pub focus_border_color: FocusBorderColor,
    /// How thick that line is (`focus_border_strength`): `normal` is two points, as it is unless the file says; `thin` is one and `strong` three.
    pub focus_border_strength: FocusBorderStrength,
    /// How that line goes from one pane to the next (`focus_border_animation`): `none` moves it at once, as it always did; `fade` and `glide` take
    /// 0.18 s, and only where motion is wanted (`reduce_motion` takes them away).
    pub focus_border_animation: FocusBorderAnimation,
    /// Whether that line has a rim light (`focus_border_sheen`, b3448): it goes from its colour at the top left corner of the pane to the same colour taken 30 per cent of the
    /// way to white at the bottom right one. Off unless the file says on: the plain line that it always was.
    pub focus_border_sheen: bool,
    /// Whether the line round the pane that has the keyboard is drawn at all (`focus_border`: on unless the file says off). Off, the pane in front looks as the others do; the colour, the
    /// strength, the opacity and the movement of the line are kept for when it is on again.
    pub focus_border: bool,
    /// How much of its own colour that line is drawn with (`focus_border_opacity`, 0.1 to 1.0, 1.0 unless the file says); a number outside that is held to it, and one that is not a number is 1.0.
    pub focus_border_opacity: f32,
    /// What the panes of a tab stand on (`pane_surface`): `cards` unless the file says `sheet`, one surface cut by thin lines with no ground between the panes. The window's
    /// side is `workspace/sheet_look.rs`; Settings, Terminal has the row.
    pub pane_surface: PaneSurface,
    /// How far the lines of a sheet go (`sheet_lines`): `between_panes` unless the file says `top_and_bottom`. It does nothing while the panes are cards.
    pub sheet_lines: SheetLines,
    /// Which way the lines of a sheet are pushed from the surface (`sheet_line_tone`): `automatic` unless the file says `darker` or `lighter`. It does nothing while the
    /// panes are cards.
    pub sheet_line_tone: SheetLineTone,
    /// Whether a pane gets the keyboard when the pointer moves over it, without a click (`focus_follows_mouse`: off unless the file says on).
    pub focus_follows_mouse: bool,
    /// `off`, `option` or `always`: whether a swipe of two fingers on the trackpad puts the list of the vertical tabs away and brings it back
    /// (`workspace/sidebar_swipe.rs`). Off until the file says otherwise. Settings has no row for it since his A980b: while `tabs_hide` is `auto` the swipe is on
    /// whatever this says (`Workspace::swipe_mode`), and with `never` the file's word is read as it always was.
    pub sidebar_swipe: SidebarSwipe,
    /// Whether the window listens to the gestures of a trackpad at all (b3489, after Rex Beta's `Use trackpad gestures`; the row `Trackpad gestures` of Settings, General): the pinch of two
    /// fingers that zooms the pane in front (`workspace/pinch_zoom.rs`) and the swipe that puts the list of the tabs away (`workspace/sidebar_swipe.rs`). On unless the file says off; off, neither is
    /// heard, whatever `sidebar_swipe` and `tabs_hide` say, and no layer is drawn to hear them. With it on, the swipe is as `sidebar_swipe` and `tabs_hide` say.
    pub trackpad_gestures: bool,
    /// Whether the window is put on the screen when Cursio starts (b3493, after Rex Beta's `Show window on launch`; the row `Window on launch` of Settings, General). On unless the file says
    /// off; off, Cursio starts in the background with the icons that `Show app icon` names, and the window comes with a click on one, the shortcut, or a folder or a link that is opened with
    /// it. A Mac's key: a PC always opens the window, and so does the first start, which has the welcome to show (`shell/launch.rs`).
    pub show_window_on_launch: bool,
    /// What the libraries under the window say that the window's own log keeps (b3638, after Rex Beta's `Set Log Level`; the row `Log level` of Settings, Diagnostics): `off` (the default) keeps none of it, and `error`, `warn` and
    /// `info` keep what is said at that level and at the more serious ones, in `window.log` (`logging.rs`). The words are made safe first, as the words of a panic are, and the file stays within its bound.
    pub log_level: LogLevel,
    /// Whether the list of what goes on (the funnel at the foot of the vertical tabs) also keeps a tab where a program that is no agent has the front of
    /// the shell, while it runs, and one whose program ended until the person has seen the tab (`build117`, t1; `workspace/idle_tabs.rs`).
    /// Off unless the file says on: the list is then agents and what rang, as it always was. What was seen is this window's own and is not
    /// kept when it closes.
    pub activity_idle: bool,
    /// Whether a tab of the list of what goes on where more than one pane is busy is listed as its name with one quiet line under it for each
    /// busy pane (`build117`, t2; `workspace/each_rows.rs`). Not said, `EACH_PROCESS_UNTIL_SAID` (on) in a person's own window, and off in a window that a script drives and in a unit test:
    /// a tab is then one row, and what the pane that speaks for it does is its second line, as it always was. The full list (the funnel not lit) has a line a tab either way.
    pub activity_each_process: bool,
    /// When the icon of a tab shows its colour (`build117`, t3; `mark::colour_shows`): `always` unless the file says another word. `agent_icons`
    /// is how colourful an icon is when it shows, and this is when it does, in the strip, the list of tabs and the overview alike.
    pub tab_icon_colour: TabIconColour,
    /// Which colour the picture on a tab icon is drawn in (`tab_icon_tint`, b3324; `widgets::card_painted`): `off` unless the file says `accent` (the look's accent) or `terminal` (the text colour of the Terminal). It is the
    /// picture of the cards of the tab icons only, and `tab_icon_colour` still says when an icon shows its colour at all.
    pub tab_icon_tint: TabIconTint,
    /// How many pane icons a tab shows at the most (`TabIconCount`, b3483): `3`, the stack a tab has always had, until the file says a number from `1` to `5`. The list of tabs at the side has room for three and shows no more.
    pub tab_icon_count: TabIconCount,
    /// Whether the tabs of the strip stretch to share the room between its left end and the buttons, all of one width from the least a tab has to
    /// its most (`build117`, t4; `tabs::fill_width`). Off unless the file says on: a tab is as wide as its name needs, as it always was. The list of
    /// tabs at the side has no strip and is not changed by it.
    pub tabs_fill: bool,
    /// How a pane with no agent in it is drawn on its tab and at the head of the pane (`build117`, t5; `mark::head_tile`): `drawn` unless the file
    /// says `plain`, which is one quiet prompt for every pane that has no agent.
    pub shell_icons: ShellIcons,
    /// What stands behind the Threads (`chat_ui::glyph_field`, `chat_ui::backdrops`): `glyphs` unless the file says `off` (the plain ground) or the key of a scene
    /// that a plugin gives (`plugin-id/scene-id`).
    pub thread_background: ThreadBackground,
    /// How the icon of a file is drawn in the Files tree and in the Changes list (`build148`; `file_icon_colour.rs`): `calm` unless the file says
    /// `colour`. Nothing about either list moves in `calm`.
    pub file_icons: FileIcons,
    /// Whether the Files panel lists what git leaves out (`show_ignored_files`: `node_modules`, `target`, build output, anything a `.gitignore` names), among the other files, a little quieter
    /// than they. On unless the file says off; a folder of them is read only when it is opened. `.git` and `.DS_Store` are never listed. Settings, Projects has the switch `Show ignored files`,
    /// under the row of the editor.
    pub show_ignored_files: bool,
    /// Whether holding Cmd for a moment shows the numbers of the first nine tabs, in the strip and in the list (`build117`, t6; `workspace/tab_numbers.rs`):
    /// the number is the key that goes to the tab (`tabs::key_numbers`). On unless the file says off (b3335: Rex Beta shows them with no switch, so a new window does; it was off
    /// until asked for at first): `false` draws nothing on a tab for Cmd.
    pub tab_numbers: bool,
    /// Whether the icon of a tab that is not in front hops while its agent asks or has ended its turn and nobody has looked (`build117`, t7; `workspace/tab_bounce.rs`): a rise
    /// of 3 points over 0.7 s, again every 3 s until the tab is looked at or answered (b3326), never where motion is not wanted. Off unless the file says on.
    pub tab_bounce: bool,
    /// Whether a tab draws the mark of how its agent stands, the dot at the corner of its card and the turning dots of a tab at work (`tab_status`, b3179, Rex Beta's `Show activity in tabs`, one choice with `tab_words` called `Tab status` in Settings;
    /// `notify::marks::keep_on_tab`). On unless the file says `false`, as a tab has always drawn it. The head of a pane and the rail are no tabs and keep their marks.
    pub tab_status: bool,
    /// Whether the tabs of the strip along the top say in words how their agents stand (his A1065, b3317 and b3318; `workspace/tab_words.rs`, `tab_announce.rs`): a capsule after the title with the word of the
    /// state, and, for a tab that is not in front, the line its agent waits with in the place of the title for five seconds when it starts to wait, in the window the person is in. What the file says; where it
    /// says nothing, on in a person's own window and off in a window that a script drives and in a unit test (`persons_own_window`, b3914). Read it through `tab_words`.
    pub tab_words: Option<bool>,
    /// `classic` or `glass`: which of the two looks of the window is worn. A file that does not say it is read from `glass`; `glass` is kept
    /// equal to it, so the older key still works in both directions. A file with neither key: `InterfaceStyle::UNTIL_SAID` (`glass`) in a person's own window and `classic` in a window that
    /// a script drives and in a unit test (`persons_own_window`).
    pub interface_style: InterfaceStyle,
    /// How much of the desktop shows through the Glass, in steps from `-4` to `4` (`GlassAmount`): `0`, the Glass as it always was, until the file says otherwise. It does nothing in the Classic style.
    pub glass_amount: GlassAmount,
    /// Whether each pane's card stands on a layer of glass of its own, under the card, in the Glass look (`workspace/pane_glass.rs`): the layer has the card's size and corners and is tinted as the
    /// window's glass is, so that each pane is a surface over the desktop and not only a wash over the one glass of the window. A Mac whose system has the liquid glass (macOS 26) draws it; there is
    /// none elsewhere, in the Classic look, and while the panes move. Off unless the file says on.
    pub pane_glass: bool,
    /// `never`, `auto` or `hidden`: whether the tabs hide until the pointer is at the edge where they stand (`auto`), or until a hand asks for them (`hidden`): the list of the vertical tabs at the left or the right edge
    /// (`workspace/sidebar_hide.rs`), the strip of the horizontal tabs at the top or the bottom (`workspace/strip_hide.rs`). `never` until the file says otherwise.
    pub tabs_hide: TabsHide,
    /// `left` or `right`: which side of the window the list of the vertical tabs stands on (`workspace/tabs_side.rs`, `sidebar::edges`). `left` until the
    /// file says otherwise; it is read with `tabs = "vertical"` and does nothing with the tabs along the top. Each side keeps the width it was given.
    pub tabs_side: TabsSide,
    /// How big the text of the sidebar's rows is, in points, from 11 to 15 (`sidebar_text.rs`): the titles of the tabs of the list and of the sessions, and the line under a title two points
    /// smaller. A number outside the range is taken to the nearest end of it. Without the key the size is the system's: a title of 12, 13 or 14 points for the small, medium or large sidebar
    /// of System Settings, Appearance (13, what the list has always had, where there is no such setting).
    pub sidebar_text_size: Option<u32>,
    /// `top` or `bottom`: which edge of the window the bar of the horizontal tabs stands at, the whole bar with its tabs (`workspace/strip_bottom.rs`). `top` until the file says
    /// otherwise; it is read with `tabs = "horizontal"` and does nothing with the list of the vertical tabs.
    pub strip_at: StripAt,
    /// `session` or `needs_you`: how the list of what goes on (the funnel at the foot of the vertical tabs) is put in order (`workspace/sidebar.rs`,
    /// `sidebar::by_need`). Not said, `EyeGroup::UNTIL_SAID` (`needs_you`) in a person's own window, and `session` in a window that a script drives and in a unit test; the list with the funnel not lit is not changed by it.
    pub eye_group: EyeGroup,
    /// `tabs`, `updated`, `created` or `title`: how the tabs of the list at the side are put in order (`workspace/sidebar.rs`, `sidebar::sorted`). `tabs` until the file says otherwise:
    /// the tabs in the order they were put in. The strip along the top is not changed by it.
    pub list_sort: ListSort,
    /// `title` or `with_model`: whether a row of a Thread in the list of the vertical tabs and in the Sessions panel has ONE more quiet line under its
    /// name, the agent and its model (`workspace/sidebar.rs`, `workspace/card/session_rows.rs`, the words in `model_line.rs`). `title` until the file says
    /// otherwise; the rows of a Terminal, the eye's rows and the rows that already have a second line are not given the line.
    pub list_rows: ListRows,
    /// `standard` or `reversed`: the order of the buttons in the head and in the foot of the list of the vertical tabs (`workspace/sidebar.rs`, `ListButtons`). `standard` until the file says otherwise; it does
    /// nothing with the tabs along the top, which have no list.
    pub list_buttons: ListButtons,
    /// `hand`, `recent` or `created`: the order that the projects stand in in the list of the vertical tabs and in the menu of its projects chip (`sidebar::project_order`, `workspace/project_follow.rs`): the order of their
    /// first tab, the project that was worked in last first, or the newest folder first. `hand` until the file says otherwise; the pinned tabs stay first, the tabs of no project stay last, and no tab is moved or closed by it.
    pub project_order: ProjectOrder,
    /// The ids of the buttons of the bar over the panes that a person hid (`chrome_buttons`): a list; an id that is none of ours is kept and
    /// does nothing, and so does `side-eye`, the funnel of the filter in the foot of the list, which is drawn whenever the list is (a list of an
    /// older file that names it is read as before and never rewritten). Not written, the calm set (the layout button, a new task and the board
    /// are hidden; the board comes back with its number while something waits); `[]` hides nothing. Read it through `bar_buttons`.
    pub bar_buttons_hidden: Option<Vec<String>>,
    /// The same for the head of a pane: not written, the calm set hides zoom, the two splits, the picture in picture and the switch between a
    /// Thread and a Terminal (`pane-switch`, which has its own key). Read it through `pane_buttons`. Two tools of the head, the pencil that names the pane (`pane-rename`) and the one that
    /// makes a Terminal new (`pane-reset`), are off until a person turns them on in Customize View, which writes `+pane-rename` or `+pane-reset` in the list: no other word turns
    /// them on, and the calm set has them off.
    pub pane_buttons_hidden: Option<Vec<String>>,
    /// `always` or `hover`: whether the window's top buttons stay drawn while the list of the vertical tabs is put away (design40; `workspace/chrome_pill.rs`). The older key of `chrome`: it
    /// is still read when the file has no `chrome` of its own and nothing writes it any more. Read it through `chrome_shows`.
    pub chrome_when_list_away: Option<ChromeWhenListAway>,
    /// `always`, `hover` or `hidden`: what the window's top row (the traffic lights, the window's buttons and, with the tabs along the top or the foot, the strip) does in every layout of
    /// the window (`workspace/chrome_pill.rs`). Not written, the older key's word where the file has that, else `ChromeShows::UNTIL_SAID` in a person's own window and `always` in a window
    /// that a script drives and in a unit test, unless `CURSIO_CHROME=calm` (as the calm set of buttons is). Read it through `chrome_shows`.
    pub chrome: Option<ChromeShows>,
    /// `native` or `mirror`: what the Browser's pages that the person opens are drawn by (`browser/native`). `native` is the system's own web view (macOS 14 and later; on Windows the one that Windows has of its own, where the PC has it, and Cursio installs none) with the
    /// person's logins kept between runs; `mirror` is the pictures of the agent's browser. Not written, the window's own default (`browser::native::model::DEFAULT_VIEW`, which is
    /// `native`), and `mirror` wherever the system cannot show the native page. `mirror` is the way back that a file can still ask for: no text of the window says it. Read it
    /// through `browser::native::model::resolve`.
    pub browser_view: Option<BrowserView>,
    /// What a new Thread of each agent starts with, by the agent's key (`[agent_start.claude]`: `model`, `effort`, `mode`, and `tools`, the level of Cursio's tools that the agent is
    /// given in place of the general one), and `open_in`, `thread` or `terminal`: where the agent opens when a door names no form. A word that is left out is the agent's own choice. The page of
    /// one agent writes it (`settings_ui/agent_page.rs`); the template does not show it (`config/agent_start.rs`).
    pub agent_start: std::collections::BTreeMap<String, AgentStart>,
    /// Which way an agent that has two is reached by, by the agent's key (`[agent_route]`: `dsh = "sdk"`): `acp`, the way every agent was reached, or `sdk`, the agent's own wire, which a bridge in this
    /// program turns into ACP (`acp/dsh_sdk.rs`). Left out, an agent is reached by ACP, and one whose card has no second way is not listed. Read it through `agent_route_of` (`config/agent_start.rs`).
    pub agent_route: std::collections::BTreeMap<String, crate::vendors::AgentRoute>,
    /// Which agents the `+` menu lists and in what order (`[agent_menu]`: `order` and `hidden`, each agent by its id in the catalogue). Left out, the list is the usual one
    /// (`config/agent_menu.rs`).
    pub agent_menu: AgentMenu,
    /// Whether the window's width follows the tab list's: with the switch on, a list that is put away takes its width off the window (the panes keep theirs) and a list
    /// that comes back gives it again, and the window is never asked for less than 480 points, nor for less than 720 points less the list's width (`workspace/sidebar_width.rs`).
    /// Off unless the file says on: the window is never resized for the list, and the panes take the room the list leaves. A full-screen or maximised window is never resized.
    pub window_follows_list: bool,
    /// Whether the list of the tabs names only the computers that are connected now (`workspace/sidebar_computers.rs`). The computer in front and any computer that has a
    /// tab in this window are listed whether or not they are connected, and one quiet line at the foot of the list says how many are left out. Off unless the file says on.
    pub computers_only_online: bool,
    /// Where ssh finds the keys that it offers to a computer (`ssh_agent`): `system`, what the environment of Cursio says (the default), `mac`, the agent that the Mac runs for the person who is
    /// logged in, or `custom`, the socket that `ssh_agent_path` names (`ssh_agent.rs`).
    pub ssh_agent: crate::ssh_agent::Choice,
    /// The socket of the agent that `ssh_agent = "custom"` names; `~/` is the home folder.
    pub ssh_agent_path: String,
    /// The picture that each computer has in the lists (`computer_icons`, `computer_looks.rs`): one entry for each, `NAME=picture`, with the name as it is written in its `[[machine]]` table and the picture one of
    /// `server`, `laptop`, `terminal`, `globe`, `bot` or `zap`. A computer with no entry has the server.
    pub computer_icons: Vec<String>,
    /// The computers that the list of the tabs leaves out (`computers_hidden`, `computer_looks.rs`), by the name in their `[[machine]]` table. One that has a tab in the window, or is in front, stays listed.
    pub computers_hidden: Vec<String>,
    /// The names of the computers over ssh that the list of the tabs names (`workspace/sidebar_computers.rs`). Empty: every computer is listed. With names, a computer that is
    /// not named is left out of the list, with its tabs, and the quiet line at the foot says how many are left out; This Mac is always listed. It holds together with
    /// `computers_only_online`: both are asked of each computer. Read as `machine_order` is: no blanks round a name, none empty, none twice.
    pub computers_shown: Vec<String>,
    /// Whether a scroll over the list of the vertical tabs walks the tabs: a notch of a wheel goes to the next tab or the one before it, and a trackpad goes one tab for each stretch of its
    /// travel (`workspace/sidebar_wheel.rs`). Off unless the file says on: the list scrolls under the wheel as it always did.
    pub tabs_wheel: bool,
    /// Which corner of the panes the strip of the floating windows that are put away stands in (`put_away_at`, `workspace/float/put_away.rs`): `bottom_left`, the foot at the left, where it has
    /// always stood, `top_left`, `top_right` or `bottom_right`. One corner for the strip of every tab; a chip that is carried and let go over another quarter of the panes writes it.
    pub put_away_at: PutAwayAt,
    /// Whether the capsule of Back and Forward is drawn, in the top bar of the tabs along the top and in the head of the list of the vertical tabs (`nav_buttons`, `workspace/nav_buttons.rs`, b4145).
    /// Off unless the file says on: a window at rest shows none. The keys of the two halves, `⌥⌘[` and `⌥⌘]`, work either way.
    pub nav_buttons: bool,
    /// The computers over ssh that were disconnected, by the name in their `[[machine]]` table (`computers_disconnected`, b4147, `machines/presence.rs`). The entry stays in the file and the
    /// window holds nothing of such a computer: its panes are let go of as removing it lets them go, nothing opens it by itself, and nothing asks what its agents do. Empty unless the file
    /// names some. Read as `machine_order` is: no blanks round a name, none empty, none twice.
    pub computers_disconnected: Vec<String>,
}

impl Config {
    /// The two looks that `theme = "auto"` moves between.
    pub fn theme_pair(&self) -> ThemePair {
        ThemePair { light: self.theme_light, dark: self.theme_dark }
    }

    /// The facts the LIST of tabs says under a name (`build130_tab_list_one_list`): none, so that every row is one line, unless the file names `tab_facts`
    /// (a person who set it keeps their line). The card that opens when a row is rested on has every fact, whatever this says (`tab_facts` itself is what
    /// the card and the overview's captions read). Never the pull request: a row says it after the name, for everyone, and not again in the line under it.
    pub fn list_facts(&self) -> crate::facts::Shown {
        if self.tab_facts_named { self.tab_facts.with(crate::facts::Fact::Pr, false) } else { crate::facts::Shown::none() }
    }
}

/// What `reduce_motion` says: the system's own switch (`auto`), or Cursio's word over it.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ReduceMotion {
    /// Whatever System Settings says.
    #[default]
    Auto,
    /// Less motion, whatever the system says.
    On,
    /// The usual motion, whatever the system says.
    Off,
}

impl ReduceMotion {
    /// The word the file has for it. No row of Settings writes it now: the row that did was joined with `Animation style`, and a press on a word of that row takes `on` out of the file.
    pub fn word(self) -> &'static str {
        match self {
            ReduceMotion::Auto => "auto",
            ReduceMotion::On => "on",
            ReduceMotion::Off => "off",
        }
    }
}

/// Whether the Mac's idle sleep is stopped while an agent works: `off` (the default) leaves it to the system, `while_working` holds it from
/// the first agent at work until 20 seconds after the last one stopped. The display is not held awake, and closing the lid still sleeps
/// the Mac.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum KeepAwake {
    #[default]
    Off,
    WhileWorking,
}

impl KeepAwake {
    /// The word the file has for it.
    pub fn word(self) -> &'static str {
        match self {
            KeepAwake::Off => "off",
            KeepAwake::WhileWorking => "while_working",
        }
    }

    /// Whether the hold is wanted at all.
    pub fn while_working(self) -> bool {
        self == KeepAwake::WhileWorking
    }
}

/// What a window does with a tab that an agent opened or asked for: goes to it, or tells the person and leaves the choice to him.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// The tab comes to the front.
    Go,
    /// The tab stays where it is, and the person is asked: the window shows a note with a Go button.
    Ask,
}

/// Whether the tab comes to the front: only when the agent asked for it and the person turned that on (`agents_may_focus`). A tab
/// that nobody asked to bring forward is never brought, whatever the switch says.
pub fn focus_for(may_focus: bool, asked: bool) -> Focus {
    if may_focus && asked { Focus::Go } else { Focus::Ask }
}

#[allow(clippy::derivable_impls)]
impl Default for Config {
    fn default() -> Self {
        Config {
            theme: ThemeChoice::default(),
            language: Language::default(),
            glass: InterfaceStyle::unsaid().is_glass(),
            tabs: TabsLayout::unsaid(),
            agent_icons: AgentIcons::default(),
            bot_icons: AgentIcons::Colour,
            tab_facts: crate::facts::Shown::default(),
            tab_facts_named: false,
            ui_scale: UiScale::default(),
            density: Density::default(),
            font: FontConfig::default(),
            terminal: TerminalConfig::default(),
            window: WindowConfig::default(),
            hotkey: HotkeyConfig::default(),
            menubar: MenubarConfig::default(),
            notifications: NotificationConfig::default(),
            voice: VoiceConfig::default(),
            rail: RailConfig::default(),
            region: RegionConfig::default(),
            capture: CaptureConfig::default(),
            tools: ToolsConfig::default(),
            usage: UsageConfig::default(),
            agents: Vec::new(),
            builtin_agents: None,
            agent_programs: Vec::new(),
            acp_agents: Vec::new(),
            own_screen_agents: Vec::new(),
            chat_tools: None,
            client_prompt: ClientPrompt::default(),
            draw_visuals: false,
            thinking_summaries: false,
            agents_may_switch_mode: false,
            show_tips: true,
            show_status_bar: true,
            new_tab: None,
            scratch_threads: None,
            checkpoints: None,
            checkpoints_max_files: None,
            checkpoints_max_mib: None,
            tsp_agents: Vec::new(),
            tsp_native: true,
            project_roots: Vec::new(),
            machines: Vec::new(),
            machine_order: Vec::new(),
            forwards: Vec::new(),
            clipboard_osc52: ClipboardOsc52::default(),
            worktree_dir: None,
            worktree_branch_prefix: None,
            worktree_cow: cfg!(target_os = "macos"),
            worktree_made_command: None,
            worktree_removed_command: None,
            worktree_clean_days: 0,
            worktree_idle_days: 0,
            merge_drop_agent_line: false,
            worktree_max_count: 0,
            worktree_max_gb: 0,
            closed_tab_keep_secs: CLOSED_TAB_KEEP_SECS,
            task_worktree: TaskWorktree::default(),
            editor: None,
            editor_kinds: EditorKinds::default(),
            schedules: Schedules::default(),
            services: Services::default(),
            next_waiting: String::new(),
            rail_everywhere: None,
            dock_badge: None,
            dock_badge_counts: None,
            show_thoughts: None,
            thread_ci_lines: None,
            thread_calls: None,
            hide_calls: None,
            new_page: None,
            send_with: None,
            send_while_working: None,
            queue_send_now: None,
            thread_width: None,
            wrap_code: None,
            thread_text: None,
            suggest_next: None,
            sticky_prompt: None,
            sticky_todos: None,
            computer_card: None,
            spell_check: None,
            model_stars: std::collections::BTreeMap::new(),
            model_hidden: std::collections::BTreeMap::new(),
            agent_program: std::collections::BTreeMap::new(),
            small_job_model: std::collections::BTreeMap::new(),
            retry_failed_turns: None,
            warm_adapters: None,
            thread_sleep: None,
            switch_carries: None,
            diff_view: DiffView::default(),
            diff_kit: false,
            browser_panel: BrowserPanel::default(),
            browser_path: None,
            browser_search: SearchEngine::default(),
            browser_zoom: BROWSER_ZOOM_DEFAULT,
            own_acp: Vec::new(),
            profiles: Vec::new(),
            voice_terms: Vec::new(),
            default_chat_agent: None,
            default_profile: None,
            limits_left: false,
            limit_near: true,
            ask_before_close_running: true,
            ask_before_unpin: false,
            ask_before_archive: false,
            limits_in_list: true,
            offer_compact: true,
            orchestration: OrchestrationConfig::default(),
            menubar_click: MenubarClick::default(),
            quick_entry: QuickEntryConfig::default(),
            quick_terminal: QuickTerminalConfig::default(),
            plugins: PluginsConfig::default(),
            plugin: std::collections::BTreeMap::new(),
            resume_agents: true,
            handoff_starts_at_once: false,
            tell_agents: false,
            agents_name_tabs: false,
            tell_where: true,
            tell_act: true,
            tell_plugins: true,
            tell_pictures: true,
            tell_sender: true,
            prompts: PromptsConfig::default(),
            legacy_rig_tables: 0,
            agents_may_focus: false,
            limit_go_on: false,
            fence_agents: false,
            remote_control: true,
            check_updates: None,
            download_updates: None,
            install_updates: true,
            agent_update_return: None,
            update_channel: None,
            reduce_motion: ReduceMotion::Auto,
            animation_style: AnimationStyle::Snappy,
            app_icon_art: AppIconArt::Auto,
            secure_keyboard_entry: false,
            auto_secure_input: true,
            secure_input_indication: true,
            hide_private: false,
            search_threads_mb: None,
            max_working_threads: None,
            task_budget: None,
            keep_awake: KeepAwake::Off,
            projects: project::Projects::default(),
            keys: KeysConfig::default(),
            keymap_prefix: None,
            chain_hints: true,
            palette_keeps_text: false,
            palette_panes: false,
            theme_light: ThemeChoice::Auto,
            theme_dark: ThemeChoice::Auto,
            terminal_command: String::new(),
            this_mac_name: String::new(),
            custom_instructions: String::new(),
            pane_style: PaneStyle::Comfortable,
            ui_font: String::new(),
            pane_head: PaneHeadShows::Hover,
            pane_buttons_at_rest: false,
            text_contrast: TextContrast::Normal,
            tint_with_theme: true,
            font_smoothing: FontSmoothing::System,
            diff_colours: DiffColours::Standard,
            autobalance_panes: false,
            fade_inactive: FadeInactive::Both,
            fade_amount: FADE_DEFAULT,
            fade_window_inactive: false,
            focus_border_color: FocusBorderColor::Default,
            focus_border_strength: FocusBorderStrength::Normal,
            focus_border_animation: FocusBorderAnimation::None,
            focus_border_sheen: false,
            focus_border: true,
            focus_border_opacity: LINE_OPACITY_DEFAULT,
            pane_surface: PaneSurface::Cards,
            sheet_lines: SheetLines::BetweenPanes,
            sheet_line_tone: SheetLineTone::Automatic,
            focus_follows_mouse: false,
            sidebar_swipe: SidebarSwipe::Off,
            trackpad_gestures: true,
            show_window_on_launch: true,
            log_level: LogLevel::Off,
            activity_idle: false,
            activity_each_process: each_process_unsaid(),
            tab_icon_colour: TabIconColour::default(),
            tab_icon_tint: TabIconTint::default(),
            tab_icon_count: TabIconCount::default(),
            tabs_fill: false,
            shell_icons: ShellIcons::default(),
            thread_background: ThreadBackground::default(),
            file_icons: FileIcons::default(),
            show_ignored_files: true,
            tab_numbers: true,
            tab_bounce: false,
            tab_status: true,
            tab_words: None,
            interface_style: InterfaceStyle::unsaid(),
            glass_amount: GlassAmount::default(),
            pane_glass: false,
            tabs_hide: TabsHide::Never,
            tabs_side: TabsSide::Left,
            sidebar_text_size: None,
            strip_at: StripAt::Top,
            eye_group: EyeGroup::unsaid(),
            list_sort: ListSort::Tabs,
            list_rows: ListRows::Title,
            list_buttons: ListButtons::Standard,
            project_order: ProjectOrder::Hand,
            bar_buttons_hidden: None,
            pane_buttons_hidden: None,
            chrome_when_list_away: None,
            chrome: None,
            browser_view: None,
            agent_start: std::collections::BTreeMap::new(),
            agent_route: std::collections::BTreeMap::new(),
            agent_menu: AgentMenu::default(),
            window_follows_list: false,
            computers_only_online: false,
            ssh_agent: crate::ssh_agent::Choice::System,
            ssh_agent_path: String::new(),
            computer_icons: Vec::new(),
            computers_hidden: Vec::new(),
            computers_shown: Vec::new(),
            tabs_wheel: false,
            put_away_at: PutAwayAt::BottomLeft,
            nav_buttons: false,
            computers_disconnected: Vec::new(),
        }
    }
}

impl Config {
    /// Whether agents that were running in the panes are resumed in their sessions when Cursio opens with a new session server.
    pub fn resume_agents(&self) -> bool {
        self.terminal.resume_agents.unwrap_or(self.resume_agents)
    }

    /// What the agent of a new thread is given of Cursio's tools: what the config says when `chat_tools` is written,
    /// and otherwise the level that goes with the Tools page (`ChatTools::of(self.tools.set)`). None while `remote_control` is off (`build105`,
    /// t6): a folder's own level is held to this one (`project::above_general`), so it cannot be raised past it either.
    pub fn chat_tools(&self) -> ChatTools {
        if !self.remote_control {
            return ChatTools::None;
        }
        self.chat_tools.unwrap_or_else(|| ChatTools::of(self.tools.set))
    }

    /// What a new tab opens (`new_tab`): what the config says, else a Thread, and in a window that a script drives (the harness sets
    /// `CURSIO_SCRIPT`; a person's window has no such variable) and in a unit test a Terminal, so that the scripts, the scenes and the tests that
    /// open a tab keep a shell. This is the one place that decides it.
    pub fn new_tab(&self) -> NewTabOpens {
        self.new_tab.unwrap_or_else(|| NewTabOpens::unsaid(cfg!(test) || std::env::var_os("CURSIO_SCRIPT").is_some()))
    }

    /// Whether a Thread started where no project is gets a folder of its own (`scratch_threads`): what the file says, else on in a person's own window and off where a script drives
    /// the window and in a unit test, so that no old script, picture or pin has a folder made for it.
    pub fn scratch_threads(&self) -> bool {
        self.scratch_threads.unwrap_or_else(persons_own_window)
    }

    /// Whether the tabs of the strip say in words how their agents stand (`tab_words`, b3914): what the file says, else on in a person's own window and off where a script drives the window
    /// and in a unit test, so that no old script, picture or pin has a capsule on its tabs.
    pub fn tab_words(&self) -> bool {
        self.tab_words.unwrap_or_else(persons_own_window)
    }

    /// The buttons of the bar over the panes that are hidden: what the file says, else the calm set (nothing hidden in a window that a
    /// script drives and in a unit test, unless `CURSIO_CHROME=calm`). `chrome_buttons::Hidden::of` is the one place that decides it.
    pub fn bar_buttons(&self) -> crate::chrome_buttons::Hidden {
        crate::chrome_buttons::Hidden::of(crate::chrome_buttons::Place::Bar, self.bar_buttons_hidden.as_deref())
    }

    /// The buttons of a pane's head that are hidden, as `bar_buttons` says it of the bar's.
    pub fn pane_buttons(&self) -> crate::chrome_buttons::Hidden {
        crate::chrome_buttons::Hidden::of(crate::chrome_buttons::Place::Pane, self.pane_buttons_hidden.as_deref())
    }

    /// What the window's top row does: the file's `chrome`, else what the older key `chrome_when_list_away` says in the new words (a person who set it keeps his choice), else
    /// `ChromeShows::UNTIL_SAID` for a person's own window and `always` where a script drives the window and in a unit test, unless `CURSIO_CHROME=calm` asks
    /// (`chrome_buttons::calm_window`).
    pub fn chrome_shows(&self) -> ChromeShows {
        self.chrome
            .or_else(|| self.chrome_when_list_away.map(ChromeShows::of_old))
            .unwrap_or(if persons_own_window() { ChromeShows::UNTIL_SAID } else { ChromeShows::Always })
    }

    /// Whether a chat keeps a checkpoint of the project at each turn, within the limits: unless the config says no. What the code asks is `project::View::checkpoints_in_chats` (the folder of
    /// the Thread); this one is the general rule, for the tests.
    #[cfg(any(test, test_support))]
    pub fn checkpoints_in_chats(&self) -> bool {
        self.checkpoints != Some(false)
    }

    /// Whether the hooks of an agent in a terminal pane keep them: only when the config says yes, for the hook is what the agent waits for.
    /// What the code asks is `project::View::checkpoints_in_hooks` (the folder of the pane); this one is the general rule, for the tests.
    #[cfg(any(test, test_support))]
    pub fn checkpoints_in_hooks(&self) -> bool {
        self.checkpoints == Some(true)
    }

    /// Whether the rail asks to be on every Space.
    pub fn rail_everywhere(&self) -> bool {
        self.rail_everywhere.unwrap_or(true)
    }

    /// Whether the Dock icon carries the number of asks that wait for the user.
    pub fn dock_badge(&self) -> bool {
        self.dock_badge.unwrap_or(true)
    }

    /// What that number counts: the asks (as it always was), or the asks and each tab whose agent finished or failed unseen.
    pub fn dock_badge_counts(&self) -> DockCounts {
        self.dock_badge_counts.unwrap_or_default()
    }

    /// The two keys about the number on the Dock icon, as the cells of the grid are asked (`grid::fires_in`): the switch that is the master of
    /// the Badge column, and the choice that is the default of its Error and its Done cell.
    pub fn dock(&self) -> grid::Dock {
        grid::Dock { badge: self.dock_badge(), counts: self.dock_badge_counts() }
    }

    /// Whether this line of the note is said when the note is (`tell_where` to `tell_sender`; the line that asks for a name is
    /// `agents_name_tabs`).
    pub fn tells(&self, line: crate::hint::Line) -> bool {
        use crate::hint::Line;
        match line {
            Line::Where => self.tell_where,
            Line::Act => self.tell_act,
            Line::Plugins => self.tell_plugins,
            Line::Pictures => self.tell_pictures,
            Line::Sender => self.tell_sender,
            Line::Name => self.agents_name_tabs,
        }
    }

    /// The lines that the switches keep, whatever `tell_agents` says: the five that each have a key, and the one that asks for a name.
    pub fn note_kept(&self) -> crate::hint::Kept {
        crate::hint::Line::IN_ORDER.into_iter().fold(crate::hint::Kept::NONE, |kept, line| kept.with(line, self.tells(line)))
    }

    /// What an agent that starts in a Cursio pane is told, or `None` when it is told nothing (`build105`, t1 and t4): the lines that the
    /// switches keep when `tell_agents` is on (all five unless a switch is off), with the line that asks it to name its tab when
    /// `agents_name_tabs` is on; and, when the note is off but a person asked for the naming, that one line alone, since turning the switch on
    /// and hearing nothing of it would be no answer. The note is put together in one place, `hint::note_of`; a note with no line is none.
    pub fn session_note(&self) -> Option<String> {
        let kept = self.note_kept();
        let kept = if self.tell_agents { kept } else { crate::hint::Kept::NONE.with(crate::hint::Line::Name, kept.has(crate::hint::Line::Name)) };
        Some(crate::hint::note_of(kept)).filter(|note| !note.is_empty())
    }

    /// Whether Cursio asks GitHub and the places of the installed agents, once a day at its start, which versions are the newest, and
    /// shows a mark when a newer one is out.
    pub fn check_updates(&self) -> bool {
        self.check_updates.unwrap_or(true)
    }

    /// What the file says of downloading a newer Cursio, whether or not the look is on: on unless it says `false`. `downloads()` is what happens.
    pub fn download_updates(&self) -> bool {
        self.download_updates.unwrap_or(true)
    }

    /// Whether a newer Cursio that the check found is downloaded: the look is on, and so is the download (it is off where the look is).
    pub fn downloads(&self) -> bool {
        self.check_updates() && self.download_updates()
    }

    /// Whether `Update` on the row of an agent presses Return after the line it types: off unless the file says `true`.
    pub fn agent_update_return(&self) -> bool {
        self.agent_update_return.unwrap_or(false)
    }

    /// Which releases the check of Cursio's own version reads (`stable` unless the file says `preview`).
    pub fn update_channel(&self) -> UpdateChannel {
        self.update_channel.unwrap_or_default()
    }

    /// How many megabytes the index of the words of the Threads may take: `session_index::DEFAULT_MB` unless the file says another number,
    /// and `0` when it says that the words are not searched.
    pub fn search_threads_mb(&self) -> u32 {
        self.search_threads_mb.unwrap_or(crate::session_index::DEFAULT_MB)
    }

    /// Whether the one search finds a message by the words said in it.
    pub fn search_threads(&self) -> bool {
        self.search_threads_mb() > 0
    }

    /// The most Threads that may work at once on this computer, when the person limits it: none where the file says nothing or says `0`.
    pub fn max_working_threads(&self) -> Option<u32> {
        self.max_working_threads.filter(|most| *most > 0)
    }

    /// What a Task may cost, in dollars, when the person sets a budget: none where the file says nothing or says `0`.
    pub fn task_budget(&self) -> Option<u32> {
        self.task_budget.filter(|dollars| *dollars > 0)
    }

    /// The person's own instructions as they are sent to an agent (`custom_instructions`): trimmed and cut at the most, and empty where there are none,
    /// which sends nothing at all.
    pub fn custom_instructions_text(&self) -> String {
        instructions_of(&self.custom_instructions)
    }

    /// Whether a Thread has a row for what the agent thought. The thoughts are kept in the session either way. A `thread_calls` that says what shows (his A1163d) answers for it (`quiet` shows them,
    /// `no-thinking` and `answers` do not); any other word, or none, leaves it to the older `show_thoughts` as ever.
    pub fn show_thoughts(&self) -> bool {
        match self.thread_calls {
            Some(ThreadCalls::Quiet) => true,
            Some(ThreadCalls::NoThinking | ThreadCalls::Answers) => false,
            _ => self.show_thoughts.unwrap_or(true),
        }
    }

    /// Whether a Thread has the line that says how the checks of its agent's pull request ended. The checks themselves are the pull request's, either way.
    pub fn thread_ci_lines(&self) -> bool {
        self.thread_ci_lines.unwrap_or(true)
    }

    /// How the work of a turn is set in a Thread (`thread_calls`): what the config says, else `grouped`, and `every` in a window that a script drives
    /// (the harness sets `CURSIO_SCRIPT`) and in a test.
    pub fn thread_calls(&self) -> ThreadCalls {
        self.thread_calls.unwrap_or_else(|| ThreadCalls::unsaid(cfg!(test) || std::env::var_os("CURSIO_SCRIPT").is_some())).layout()
    }

    /// Which calls a Thread leaves out of its rows: what `thread_calls` says where it is `quiet`, `no-thinking` or `answers` (his A1163d), else what `hide_calls` says, else none of them.
    pub fn hide_calls(&self) -> HideCalls {
        match self.thread_calls {
            Some(ThreadCalls::Quiet) => HideCalls::Worked,
            Some(ThreadCalls::Answers) => HideCalls::Answers,
            Some(ThreadCalls::NoThinking) => HideCalls::Nothing,
            _ => self.hide_calls.unwrap_or_default(),
        }
    }

    /// The word of the one choice `Thread detail` that reads as the file stands (his A1163d). A `thread_calls` of `quiet`, `no-thinking` or `answers` is that word; else the older keys are
    /// read as ever and the nearest word is the one: `answers` for `hide_calls = "answers"`, `quiet` for the calls that are left out in part or in all, `no-thinking` for thoughts that are off while the calls are
    /// grouped, and the way the calls are set otherwise. A file that says more than one word has can say (every call and no thinking) shows the way of the calls, and what it says still holds until the
    /// choice is pressed, which writes the one word and takes the older keys out.
    pub fn thread_shows(&self) -> ThreadCalls {
        match self.thread_calls.filter(|calls| calls.says_what_shows()) {
            Some(word) => word,
            None => match self.hide_calls() {
                HideCalls::Answers => ThreadCalls::Answers,
                HideCalls::Worked | HideCalls::All => ThreadCalls::Quiet,
                HideCalls::Nothing if !self.show_thoughts() && self.thread_calls() == ThreadCalls::Grouped => ThreadCalls::NoThinking,
                HideCalls::Nothing => self.thread_calls(),
            },
        }
    }

    /// Whether the switch of the compact layout reads on (his A1163d): the rows of the lists (`density`) or the head of a pane (`pane_style`) are compact. Both keys are still read each by itself, so a file
    /// or a line of the palette that says only one of them shows the switch on, and a press of the switch puts both the same way.
    pub fn compact_layout(&self) -> bool {
        self.density == Density::Compact || self.pane_style == PaneStyle::Compact
    }

    /// Which key sends a message from the field of a Thread: Return unless the file says Command and Return.
    pub fn send_with(&self) -> SendWith {
        self.send_with.unwrap_or_default()
    }

    /// What the key that sends does while the agent works: queue the message unless the file says steer.
    pub fn send_while_working(&self) -> SendWhileWorking {
        self.send_while_working.unwrap_or_default()
    }

    /// What `Send now` on a message that waits does while the agent works: stop the turn and send the message first, unless the file says steer.
    pub fn queue_send_now(&self) -> QueueSendNow {
        self.queue_send_now.unwrap_or_default()
    }

    /// How wide the column of a Thread is at most: 780 points unless the file says another step.
    pub fn thread_width(&self) -> ThreadWidth {
        self.thread_width.unwrap_or_default()
    }

    /// Whether long lines of code and of a diff wrap: not unless the file says so. What a command printed always wraps.
    pub fn wrap_code(&self) -> bool {
        self.wrap_code.unwrap_or(false)
    }

    /// How big the agent's words are in a Thread: 15 points unless the file says another step.
    pub fn thread_text(&self) -> ThreadText {
        self.thread_text.unwrap_or_default()
    }

    /// Whether the empty field of a Thread offers the grey prediction of the next message: it does, unless the file says it does not.
    pub fn suggest_next(&self) -> bool {
        self.suggest_next.unwrap_or(true)
    }

    /// Whether the card with the message that an answer is for sticks to the top of a Thread: it does, unless the file says it does not.
    pub fn sticky_prompt(&self) -> bool {
        self.sticky_prompt.unwrap_or(true)
    }

    /// Whether the drawer with the agent's to-dos sticks to the top of a Thread: it does, unless the file says it does not.
    pub fn sticky_todos(&self) -> bool {
        self.sticky_todos.unwrap_or(true)
    }

    /// Whether a Thread shows the card of the windows that the agent looks at while it works with a computer: it does, unless the file says it does not.
    pub fn computer_card(&self) -> bool {
        self.computer_card.unwrap_or(true)
    }

    /// Whether the field of a Thread underlines the words that the system's dictionary calls wrong: it does not, unless the file says it does.
    pub fn spell_check(&self) -> bool {
        self.spell_check.unwrap_or(false)
    }

    /// The models starred for the agent whose key is `agent` (`claude`), in the order they were starred: none where the file has none.
    pub fn stars_of(&self, agent: &str) -> &[String] {
        self.model_stars.get(agent).map_or(&[], Vec::as_slice)
    }

    /// The models that the list of models of the agent whose key is `agent` leaves out, as the values that the agent gives them: none where the file has none, which is every list
    /// as it was.
    pub fn hidden_of(&self, agent: &str) -> &[String] {
        self.model_hidden.get(agent).map_or(&[], Vec::as_slice)
    }

    /// The line that starts the built-in agent whose key is `agent`, in place of the card's own: none where the file has none, which is every agent started as it was.
    pub fn program_of(&self, agent: &str) -> Option<&str> {
        self.agent_program.get(agent).map(String::as_str)
    }

    /// The model that writes the small jobs of the agent whose key is `agent`. None where the person has not chosen one, and then the small jobs
    /// are written as they always were, by the model that the Thread started with.
    pub fn small_job_model_of(&self, agent: &str) -> Option<&str> {
        self.small_job_model.get(agent).map(String::as_str)
    }

    /// Whether a turn that the service failed before the agent said or did anything is sent again by itself (`acp::engine::retry`): it is
    /// unless the file says it is not. A login, a limit and a turn in which the agent did something are never sent again, whatever this says.
    pub fn retry_failed_turns(&self) -> bool {
        self.retry_failed_turns.unwrap_or(true)
    }

    /// Whether the window may hold one started adapter of an agent that is slow to answer `initialize`, ready for the next switch to its Thread
    /// (`workspace/warm.rs`): it may unless the file says it may not. What a held adapter costs is what the agent's own process costs, so a person who
    /// would rather not pay it turns this off, and every Thread starts its adapter when it is asked for.
    pub fn warm_adapters(&self) -> bool {
        self.warm_adapters.unwrap_or(true)
    }

    /// How long a Thread must be quiet before its agent is let go of: half an hour unless the file says otherwise.
    pub fn thread_sleep(&self) -> ThreadSleep {
        self.thread_sleep.unwrap_or_default()
    }

    /// What goes along when a Thread is switched to another agent and the person has not chosen on that Thread's hand-off door: everything unless the file says
    /// `summary` or `plan`.
    pub fn switch_carries(&self) -> SwitchCarries {
        self.switch_carries.unwrap_or_default()
    }

    /// The machine called that, however it is written.
    pub fn machine(&self, name: &str) -> Option<&MachineConfig> {
        let name = name.trim();
        self.machines.iter().find(|machine| machine.name.trim().eq_ignore_ascii_case(name))
    }

    /// The forwards of the computer called that, in the order they are written.
    pub fn forwards_of(&self, machine: &str) -> Vec<&ForwardConfig> {
        let machine = machine.trim();
        self.forwards.iter().filter(|forward| forward.machine.eq_ignore_ascii_case(machine)).collect()
    }

    /// What the machines are called, for a message.
    pub fn machine_names(&self) -> String {
        if self.machines.is_empty() {
            return "none is set up: see [[machine]] in the config".to_string();
        }
        self.machines.iter().map(|machine| machine.name.trim()).collect::<Vec<_>>().join(", ")
    }

    /// Reads the config file. A missing file is normal; a value that is not what its key takes is left out and reported with the rest of the
    /// file used (`parse_keeping_the_good_keys`); a file that is not TOML at all is reported and the defaults are used.
    pub fn load() -> (Config, Option<String>) {
        Config::load_from(&config_path())
    }

    /// `load` for the file at `path`: all that it does is done here, so that a test can give it a file of its own (and the import dialog, which
    /// reads the keys of the config that it writes to).
    pub fn load_from(path: &std::path::Path) -> (Config, Option<String>) {
        let text = match crate::os_fs::read_text(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return (Config::default(), None);
            }
            Err(error) => {
                return (
                    Config::default(),
                    Some(crate::io_words::cannot("read", path.display(), &error)),
                );
            }
        };
        match Config::parse_keeping_the_good_keys(&text) {
            Ok((config, left_out)) if left_out.is_empty() => (config, None),
            Ok((config, left_out)) => (config, Some(format!("{}: {}", path.display(), LeftOut::said_in_a_line(&left_out)))),
            // The line and the column, as the other files of a project say them (`mistake_in`), and not the parser's own text, which is
            // several lines with a piece of the file in it.
            Err(error) => (
                Config::default(),
                Some(format!("{}: {}", path.display(), Config::mistake_in(&text, &error))),
            ),
        }
    }

    /// The config as it was read to its END, for what must not act on a guess: the plugin host turns plugins on and off by what the file says. None where the file was not read whole: it could
    /// not be read, its text is not TOML (a file that a person is in the middle of typing is not, for a moment, and `load` gives the defaults then, which say that no plugin is on), or a value of
    /// `plugin` or `plugins`, where the plugins are said, was left out (`parse_keeping_the_good_keys`). A file that is not there is whole: what a person has until they write one is the
    /// defaults, and the plugins that come with the app start by them (b4838).
    pub fn load_whole() -> Option<Config> {
        Config::load_whole_from(&config_path())
    }

    /// `load_whole` for the file at `path`: all that it does is done here, so that a test can give it a file of its own.
    pub fn load_whole_from(path: &std::path::Path) -> Option<Config> {
        let text = match crate::os_fs::read_text(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Some(Config::default()),
            Err(_) => return None,
        };
        let (config, left_out) = Config::parse_keeping_the_good_keys(&text).ok()?;
        let of_plugins = |key: &str| ["plugin", "plugins"].iter().any(|table| key == *table || key.strip_prefix(*table).is_some_and(|rest| rest.starts_with(['.', '['])));
        left_out.iter().all(|left| !of_plugins(&left.key)).then_some(config)
    }

    /// What is wrong with the text of a config file, in a line: where, and what. A path of Windows in a string in double quotes (`"C:\Users\me"`) is told in words of its own and at its
    /// backslash (`backslash_that_begins_an_escape`): TOML says what the escape that it found lacks, and not that a backslash begins one there (b2462).
    pub fn mistake_in(text: &str, error: &toml::de::Error) -> String {
        let at = error.span().map_or(0, |span| span.start);
        if let Some(backslash) = backslash_that_begins_an_escape(text, at, error.message()) {
            let (line, column) = place_in(text, backslash);
            return format!("line {line}, column {column}: {BACKSLASH_BEGINS_AN_ESCAPE}");
        }
        let (line, column) = place_in(text, at);
        format!("line {line}, column {column}: {}", error.message())
    }

    pub fn parse(text: &str) -> Result<Config, toml::de::Error> {
        let config: Config = toml::from_str(text)?;
        Ok(Config::settled(config, text))
    }

    /// `parse`, but a value that is not what its key takes (a number where a word is, a word that no choice of the key is) is left out,
    /// as if the key were not in the file, and told in the second part of the answer, while every other key is read (`fix150`, b460: one
    /// word of a newer build, or one slip of a hand, used to cost the whole file, the computers and the agents with it; Tern fixed the same
    /// in 0.9.7 and 0.9.8). What is not TOML at all (a line that is no key, a string that is not closed) leaves nothing to keep, and so does
    /// a mistake that cannot be put at one value: those are the error, as they always were.
    pub fn parse_keeping_the_good_keys(text: &str) -> Result<(Config, Vec<LeftOut>), toml::de::Error> {
        let mut table = toml::de::DeTable::parse(text)?;
        let mut left_out = Vec::new();
        // A path that TOML read well and that holds a tab or a line end was written with a backslash of Windows in double quotes (b2597).
        cut_out_paths_with_control_characters(table.get_mut(), text, &mut left_out);
        loop {
            match Config::deserialize(toml::de::Deserializer::from(table.clone())) {
                Ok(config) => {
                    // The reader goes through the keys in the order of its own table, not of the file: the first told is the first written.
                    left_out.sort_by_key(|left: &LeftOut| (left.line, left.column));
                    return Ok((Config::settled(config, text), left_out));
                }
                Err(error) => {
                    // Each pass takes one value out, so the passes are as many as the values of the file at the most; a file that is
                    // that bad is not worth the work.
                    let located = error.span().filter(|_| left_out.len() < MOST_LEFT_OUT).and_then(|span| {
                        let mut keys = Vec::new();
                        let began = cut_out(table.get_mut(), &span, &mut keys)?;
                        Some((keys.join("."), began))
                    });
                    let Some((key, began)) = located else {
                        // A mistake that is at no value is the file's: it is the error that the strict reader gives, as it always was.
                        return Err(toml::from_str::<Config>(text).err().unwrap_or(error));
                    };
                    let (line, column) = place_in(text, began);
                    left_out.push(LeftOut { key, line, column, said: error.message().to_string() });
                }
            }
        }
    }

    /// A config as a file said it, brought to what the window works with: what is set together is put right, what has no sense is held
    /// to what has, and what an older build called by another name is read from it.
    fn settled(mut config: Config, text: &str) -> Config {
        // The prefix is a key of the file's top and a part of the keys for whoever reads them: a prefix of spaces is none.
        config.keymap_prefix = config.keymap_prefix.take().map(|prefix| prefix.trim().to_string()).filter(|prefix| !prefix.is_empty());
        config.keys.prefix = config.keymap_prefix.clone();
        config.font.settle();
        config.font.family_named = names_a_family(text);
        config.tab_facts_named = names_tab_facts(text);
        // The two keys of the style are made one: the style's own word wins, and one line says it when `glass` said otherwise.
        let (style, disagree) = style_in(text);
        config.interface_style = style;
        config.glass = style.is_glass();
        if let Some(line) = disagree {
            note!("{line}");
        }
        let scale_asked = config.ui_scale.0;
        config.ui_scale = UiScale::snapped(i64::from(scale_asked));
        if let Some(line) = ui_scale_said(scale_asked, config.ui_scale) {
            note!("{line}");
        }
        config.glass_amount = GlassAmount::snapped(i64::from(config.glass_amount.0));
        config.tab_icon_count = TabIconCount::snapped(i64::from(config.tab_icon_count.0));
        config.terminal.scrollback = config.terminal.scrollback.min(100_000);
        config.terminal.scrollback_saved = config.terminal.scrollback_saved.min(crate::scrollsave::MOST_LINES);
        config.terminal.scroll_speed = scroll_speed_of(config.terminal.scroll_speed);
        let asked = config.terminal.cursor_blink_interval;
        config.terminal.cursor_blink_interval = asked.clamp(BLINK_INTERVALS.0, BLINK_INTERVALS.1);
        if config.terminal.cursor_blink_interval != asked {
            note!("config: terminal.cursor_blink_interval {asked} is outside {} to {}; {} is used", BLINK_INTERVALS.0, BLINK_INTERVALS.1, config.terminal.cursor_blink_interval);
        }
        config.rail.undo = if config.rail.undo.is_finite() { config.rail.undo.clamp(0.0, 10.0) } else { RailConfig::default().undo };
        // The floor is the smallest the window works at (`max` puts a NaN there), and the ceiling is the biggest real screen: `inf` and `1e30`
        // passed the floor, and reached the system's window.
        config.window.width = config.window.width.max(560.0).min(WINDOW_MOST.0);
        config.window.height = config.window.height.max(360.0).min(WINDOW_MOST.1);
        config.hotkey.height = if config.hotkey.height.is_finite() {
            config.hotkey.height.clamp(0.2, 1.0)
        } else {
            HotkeyConfig::default().height
        };
        // A program is a name, as `ps` shows it.
        let mut programs = std::collections::HashSet::new();
        config.agent_programs.retain_mut(|program| {
            *program = program.trim().to_string();
            !program.is_empty()
                && !program.contains(|c: char| c.is_whitespace() || c == '/' || c.is_control())
                && programs.insert(program.clone())
        });
        // An agent is named as the palette shows it, once.
        let mut acp = std::collections::HashSet::new();
        config.acp_agents.retain_mut(|name| {
            *name = name.trim().to_string();
            !name.is_empty() && !name.contains(char::is_control) && acp.insert(crate::fold::lower(name))
        });
        config.acp_agents.truncate(MOST_ACP);
        config.model_stars = tidy_stars(std::mem::take(&mut config.model_stars));
        config.model_hidden = tidy_stars(std::mem::take(&mut config.model_hidden));
        config.agent_program.retain(|agent, line| {
            *line = line.trim().to_string();
            !agent.trim().is_empty() && usable_program_line(line)
        });
        config.small_job_model.retain(|agent, model| {
            *model = model.trim().to_string();
            !agent.trim().is_empty() && usable_model_value(model)
        });
        let mut own = std::collections::HashSet::new();
        config.own_screen_agents.retain_mut(|name| {
            *name = name.trim().to_string();
            !name.is_empty() && !name.contains(char::is_control) && own.insert(crate::fold::lower(name))
        });
        config.own_screen_agents.truncate(MOST_ACP);
        let mut speaking = std::collections::HashSet::new();
        config.tsp_agents.retain_mut(|name| {
            *name = name.trim().to_string();
            !name.is_empty() && !name.contains(char::is_control) && speaking.insert(crate::fold::lower(name))
        });
        config.tsp_agents.truncate(MOST_ACP);
        // A folder to look for projects in is a path from the home folder or the root of the disk.
        let mut roots = std::collections::HashSet::new();
        config.project_roots.retain_mut(|root| {
            let typed = root.trim().to_string();
            *root = typed.trim_end_matches(crate::os_paths::separators()).to_string();
            let kept = (crate::os_paths::tilde_below(root).is_some() || crate::os_paths::is_rooted(root)) && roots.insert(root.clone());
            if !kept && let Some(line) = whole_disk_said(&typed) {
                note!("{line}");
            }
            kept
        });
        config.project_roots.truncate(MOST_ROOTS);
        // A folder for tasks that is only blanks is none (a path that is no good is told when a task is made).
        config.worktree_dir = config.worktree_dir.take().map(|dir| dir.trim().to_string()).filter(|dir| !dir.is_empty());
        // The commands of a Worktree that is made or removed: trimmed, and none where the text is empty or cannot be a command.
        for command in [&mut config.worktree_made_command, &mut config.worktree_removed_command] {
            *command = command.take().map(|text| text.trim().to_string()).filter(|text| usable_hook_command(text));
        }
        // The blanks round a prefix of branches are not part of it, and one of only blanks is the empty prefix, which is kept (no prefix is a choice, and is not the key's absence).
        config.worktree_branch_prefix = config.worktree_branch_prefix.take().map(|prefix| prefix.trim().to_string());
        // The zoom that a page opens at is held to the ends of the steps that a page's own zoom goes by (a number that is a typing mistake is not a page of no size).
        config.browser_zoom = config.browser_zoom.clamp(BROWSER_ZOOM_LEAST, BROWSER_ZOOM_MOST);
        // A year is the most that a clean-up waits (a number that is a typing mistake is not a Worktree kept for a lifetime).
        config.worktree_clean_days = config.worktree_clean_days.min(MOST_CLEAN_DAYS);
        config.worktree_idle_days = config.worktree_idle_days.min(MOST_CLEAN_DAYS);
        config.worktree_max_count = config.worktree_max_count.min(MOST_WORKTREE_COUNT);
        config.worktree_max_gb = config.worktree_max_gb.min(MOST_WORKTREE_GB);
        config.closed_tab_keep_secs = config.closed_tab_keep_secs.min(MOST_CLOSED_TAB_KEEP_SECS);
        config.next_waiting = config.next_waiting.trim().to_string();
        config.editor = config.editor.take().map(|name| name.trim().to_string()).filter(|name| !name.is_empty());
        config.editor_kinds.settled();
        // The blanks round the path of a chosen browser are not part of it, and one of only blanks is none.
        config.browser_path = config.browser_path.take().map(|path| path.trim().to_string()).filter(|path| !path.is_empty());
        // A machine needs a name to be told apart by and somewhere to go;
        // the first of two with the same name is the one.
        let mut seen = std::collections::HashSet::new();
        config.machines.retain(|machine| {
            !machine.name.trim().is_empty()
                && !machine.host.trim().is_empty()
                && seen.insert(machine.name.trim().to_string())
        });
        // The computers stand in the order the person left them in; the ones that order does not name come after, as they were written.
        crate::machine_order::tidy(&mut config.machine_order);
        // The computers that the list of the tabs names are kept as plain names, with the same care as the order.
        crate::machine_order::tidy(&mut config.computers_shown);
        crate::machine_order::tidy(&mut config.computers_disconnected);
        crate::machine_order::tidy(&mut config.voice.send_words);
        voice_terms::settle(&mut config.voice_terms, &config.voice.send_words);
        config.machines = crate::machine_order::sorted(std::mem::take(&mut config.machines), &config.machine_order, |machine| machine.name.trim());
        // A forward needs a computer, two ports that are ports, and a port here that no other forward has.
        let mut ports = std::collections::HashSet::new();
        config.forwards.retain_mut(|forward| {
            forward.machine = forward.machine.trim().to_string();
            if forward.remote == 0 {
                forward.remote = forward.local;
            }
            forward.label = forward.label.take().map(|label| label.trim().to_string()).filter(|label| !label.is_empty());
            if forward.name.trim().is_empty() {
                forward.name = format!("{}:{}", forward.machine, forward.local);
            }
            !forward.machine.is_empty() && forward.local != 0 && forward.remote != 0 && ports.insert(forward.local)
        });
        config.schedules.settle(&config.machines);
        config.services.settle();
        profile::settle(&mut config.profiles);
        agent_start::settle(&mut config.agent_start);
        agent_start::settle_routes(&mut config.agent_route);
        agent_menu::settle(&mut config.agent_menu);
        let mut enabled_plugins = std::collections::HashSet::new();
        config.plugins.enabled.retain_mut(|id| {
            *id = id.trim().to_string();
            crate::plugin_host::is_valid_plugin_id(id) && enabled_plugins.insert(id.clone())
        });
        let mut disabled_plugins = std::collections::HashSet::new();
        config.plugins.disabled.retain_mut(|id| {
            *id = id.trim().to_string();
            crate::plugin_host::is_valid_plugin_id(id) && disabled_plugins.insert(id.clone())
        });
        // The master switch of remote control (`build105`, t6): off shuts the two caps that every reader takes from these fields (the server at
        // each request, the command line and the window each from their own reading of the file), so each refuses in the words it has when the
        // cap itself is off; `chat_tools()` shuts the third. The file keeps the person's own words for when the switch is turned back on.
        if !config.remote_control {
            config.agents_may_focus = false;
            config.orchestration.enabled = false;
        }
        if let Ok(table) = toml::from_str::<toml::Value>(text) {
            if let Some(on) = table.get("orchestration").and_then(|o| o.get("tell_agents")).and_then(toml::Value::as_bool) {
                config.tell_agents |= on;
            }
            let term_table = table.get("terminal").and_then(toml::Value::as_table);
            if term_table
                .and_then(|t| t.get("terminal_min_contrast").or_else(|| t.get("min_contrast")))
                .is_none()
                && let Some(on) = table
                    .get("terminal_min_contrast")
                    .or_else(|| table.get("min_contrast"))
                    .and_then(toml::Value::as_bool)
            {
                config.terminal.terminal_min_contrast = on;
            }
            if term_table.and_then(|t| t.get("paste_confirm")).is_none()
                && let Some(on) = table.get("paste_confirm").and_then(toml::Value::as_bool)
            {
                config.terminal.paste_confirm = on;
            }
            if term_table.and_then(|t| t.get("copy_on_select")).is_none()
                && let Some(on) = table.get("copy_on_select").and_then(toml::Value::as_bool)
            {
                config.terminal.copy_on_select = on;
            }
            if term_table.and_then(|t| t.get("option_as_meta")).is_none()
                && let Some(val) = table.get("option_as_meta")
                && let Some(on) = parse_option_as_meta_value(val)
            {
                config.terminal.option_as_meta = on;
            }
            // The word behind the yes or no (which Option key): the table's own key wins over the one above it, as for the yes or no. A value
            // that is none of the words was refused above and leaves the default, `auto`.
            if let Some(key) = term_table.and_then(|t| t.get("option_as_meta")).or_else(|| table.get("option_as_meta")).and_then(OptionKey::from_value) {
                config.terminal.option_key = key;
            }
            config.legacy_rig_tables = match table.get("rig") {
                Some(toml::Value::Array(items)) => items.len().max(1),
                Some(_) => 1,
                None => 0,
            };
            let mut projects = project::Projects::read(table.get("projects"), crate::procinfo::home().as_deref());
            projects.in_file_order(text);
            projects.settle(&config);
            config.projects = projects;
            // `[[key_mode]]` is read as text too, a table at a time, and judged by the window (`keymap::modes`).
            config.keys.modes = key_modes::KeyModes::read(table.get("key_mode"));
            // So is `[[key_run]]`, the keys that run a program: the words, a table at a time (`keymap::scripts` judges them).
            config.keys.runs = key_runs::KeyRuns::read(table.get("key_run"));
            // And `[[key_commands]]`, the keys that run several commands one after another: the words, a table at a time (`keymap::run_commands` judges them).
            config.keys.commands = key_commands::KeyCommands::read(table.get("key_commands"));
        }
        config
    }

    /// Set of enabled plugin IDs: `[plugins] enabled`, and the plugins that come with the app unless `[plugins] disabled` names them.
    pub fn enabled_plugins_set(&self) -> std::collections::HashSet<String> {
        crate::plugin_included::on(self, &crate::plugin_included::Roots::here()).into_iter().collect()
    }

    /// Per-plugin user config (`env` + `settings`) converted for `plugin_host`.
    pub fn plugin_user_configs(&self) -> std::collections::BTreeMap<String, crate::plugin_host::PluginUserConfig> {
        self.plugin
            .iter()
            .map(|(id, entry)| {
                (
                    id.clone(),
                    crate::plugin_host::PluginUserConfig {
                        env: entry.env.clone(),
                        settings: entry.settings.clone(),
                        watch: entry.watch,
                    },
                )
            })
            .collect()
    }
}

/// What a new config file says: every setting, at its default, commented
/// out, so that the file is documentation until something is changed.
pub const TEMPLATE: &str = r##"# Cursio settings. Everything is optional; what is left out has the value
# shown here. What is changed in the Settings window (⌘,) is written here and
# is in effect at once, with these words left as they are; what is changed
# here by hand is taken up within a second, when the file is saved (what is
# for the next time Cursio opens is said to be). `cursio doctor` (Check
# Setup, in the palette) says what is set up for Cursio, and what is not.

# "auto" follows the system; "light" and "dark" fix it. Or the id of a named
# look for the whole window, as "Change theme…" in the palette lists them:
# solarized-dark, solarized-light, gruvbox-dark, gruvbox-light, nord, dracula,
# tokyo-night, catppuccin-mocha, catppuccin-latte, one-dark, rose-pine,
# everforest-dark, kanagawa, ayu-mirage, one-light, rose-pine-dawn,
# tokyo-night-day, everforest-light, kanagawa-lotus, ayu-light, monokai,
# github-dark, material, ember, moss, graphite, amethyst, rosewood, lagoon,
# wisteria, pebble. A look that came from another terminal
# (`cursio import`) is "imported-" and its name, with a file in the folder
# `schemes` beside this one. An id that is not known is "auto".
# theme = "auto"

# While the theme is "auto": the look worn while the system is light, and the one
# worn while it is dark, each the id of a named look as above. The window follows
# the system between the two while it is open, with no restart; a side that is
# left out is Cursio's own for it, so with neither said "auto" follows the system
# between Cursio's own two. A named theme above ignores both. An id that is not
# known is Cursio's own look for that side.
# theme_light = "solarized-light"
# theme_dark = "nord"

# The language of the window's words: "en" is English (what you get when this
# is left out), "ru" is Russian and "auto" follows the system's list of
# languages. A place that has no words yet in the language says it in English. It
# is read when Cursio starts, so a change is seen the next time it opens. (The
# language that dictation listens in is `language` under `[voice]`, which is
# another key.)
# language = "en"

# Whether the desktop shows faintly through the window, blurred (macOS). It is
# off while System Settings asks for Reduce transparency, and the edges of boxes
# and the dividers are firmer while it asks for Increase contrast (both are read
# when Cursio starts). The older form of interface_style below: a window of your own
# has it on until the file says false here or names an interface_style.
# glass = true

# Which of the two looks the window wears: "classic" (solid panels and controls, as Cursio
# always looked) or "glass" (the desktop shows faintly through the strip, the sidebar, the
# panels and the panes, and the controls are lighter washes on it). The palette's Change
# interface style and the first row of Settings, Appearance write this key and glass
# together, equal. A file with only glass is read as the style it names; when both are
# there and disagree, this key is used. Without either key a window of your own wears
# "glass"; "classic" keeps the solid look. Reduce transparency makes the window Classic
# until the system stops asking for it.
# interface_style = "glass"

# How much of the desktop shows through the Glass, in steps from -4 to 4: 0 is the Glass as it is,
# each step up lets more of the desktop through (4 is the clear glass) and each step down lets less
# through. It does nothing in the Classic style. Settings, Appearance has the row `Glass amount`.
# glass_amount = 0
# Whether each pane stands on a layer of glass of its own in the glass look: the size and
# the corners of its card, over the glass that the window has (macOS 26 and later). Off:
# the cards are washes over the window's one glass. A pane has none while it zooms, splits
# or slides in, while the drawer of the list is over it, or when the fade of the panes that
# are not in front has cleared its card.
# pane_glass = false

# Whether the window moves less: "auto" follows System Settings (Accessibility,
# Display, Reduce motion), "on" and "off" are Cursio's own word over it. Read
# when Cursio starts or the file changes. Less motion keeps what only fades and drops
# what travels: a card comes up clear and does not rise, and a busy mark pulses slowly
# where it stands. Settings has no row for it: its row of motion is animation_style.
# reduce_motion = "auto"

# How the panes, the line round the pane in front and the list of tabs move: "snappy" (quick, no swing, as they always did), "natural" (a little
# slower, with a slight swing past the end) or "off" (they are at their places at once). Reduce motion is stronger than all three. Read when the
# file changes.
# animation_style = "snappy"

# Which artwork the app's icon shows in the Dock (a Mac): "auto" (the light one on a light Mac and the dark one on a dark Mac), "light" or "dark" (that
# artwork whatever the Mac's look is), or "ember", "moss" or "slate" (the same creature on a plate of that colour). Read when the file changes.
# app_icon_art = "auto"

# How big the interface is, in per cent: 85 to 140, in steps of 5. The text of
# the panes has its own size, font.size below. Command-Option-plus, minus and
# 0 change it (Command-plus, minus and 0 change the text of the panes).
# ui_scale = 100

# "comfortable" or "compact": how tall the rows of the lists are (the
# sessions, the files, the changes, the tabs of the sidebar, the palette and
# the settings). The switch Compact layout of Settings puts this and pane_style
# the same way.
# density = "comfortable"

# "comfortable" or "compact": how tall the head of a pane is (its tile, name and buttons) and how much
# room it keeps round them. Compact is one step lower with narrower padding; the words of the head and of
# the panes are the same size. The rows of the lists are density's, not this key's.
# The switch Compact layout of Settings writes both.
# pane_style = "comfortable"

# The family that the words of the window are drawn in (the menus, the lists, the tabs and the settings). Empty is the system's own
# family, as it always was. The text of a pane and the code of a Thread keep their own, [font] family and code_family. A family that
# this computer does not have is drawn in the system's own. Settings, Appearance, "Interface font" writes this.
# ui_font = ""

# "always", "hover" or "hidden": when the head of a pane is drawn. Hover is the head as it always was: clear until
# the pointer is on its pane, and drawn at rest where the pane asks you for something. Always draws every head
# whole at all times. Hidden draws a head only where its pane asks you for something, or where the command
# "Reveal pane head" of the palette brought it, until the command is run again.
# pane_head = "hover"

# Keep the buttons of a pane's head in sight, faint, while the pointer is elsewhere; they are whole under the pointer. Off, they are clear until
# the pointer is on the head. It does nothing where pane_head is "hidden" or "always".
# pane_buttons_at_rest = false

# "normal" or "higher": how far the words of the window stand from what is behind them. Higher takes the main words
# further towards white on a dark look and towards black on a light one, and the quiet and the faintest words to a
# higher floor. The text of a pane is not this key's: terminal_min_contrast is its own.
# text_contrast = "normal"

# Whether the colours of the look you wear are on the window itself: the list at the side, the bars, the ground and what
# floats. True is how it has always been. False keeps those in Cursio's own colours (the dark or the light ones) under
# panes, terminals and Threads that wear the look. Cursio Dark and Cursio Light are Cursio's own either way.
# tint_with_theme = true

# "system" or "antialiased": how a Mac draws pale text on a dark look. System is what the Mac does, which makes the
# strokes about a fifth wider than the font's own. Antialiased turns that off for Cursio only (the text of the other
# programs is not touched), so that the text has the weight of its font. A light look is the same either way. It is
# read when Cursio starts, and it is a Mac's key: another system ignores it.
# font_smoothing = "system"

# "standard", "colour_blind" or "high_contrast": the colours that an added line and a removed line are drawn in.
# Standard is the green and the red of the look. Colour blind is a blue and an orange that stay two colours where
# green and red do not. High contrast takes the marks as far from what is behind them as 7 to 1 and lays a
# heavier fill under a changed line. Nothing else of the look moves.
# diff_colours = "standard"

# "off", "option" or "always": a swipe of two fingers across the trackpad puts the list of the vertical tabs
# away (to the left) and brings it back (to the right), beginning anywhere over the window.
# With "option" it counts only while Option is held from the first touch to the lift. It never begins over a
# program that has the mouse, over a block of code or a table that goes sideways by itself, or while a sheet or a menu is open, and it does nothing with the tabs along the
# top. It does not change `tabs`: the list that was put away is back when Cursio opens again. Settings has no row for
# this key: while `tabs_hide` is "auto" the swipe is on whatever this says, and with "never" it is what it has always been.
# sidebar_swipe = "off"

# Whether Cursio listens to the gestures of a trackpad at all: the pinch of two fingers that zooms the pane in front (fingers that spread zoom it, fingers
# that close put it back) and the swipe that puts the list of the vertical tabs away (see `sidebar_swipe`). Off turns both off, whatever `sidebar_swipe` says.
# The row `Trackpad gestures` of Settings, General, is this key. A wheel with notches is no gesture.
# trackpad_gestures = true

# Whether the window is put on the screen when Cursio starts. false starts Cursio in the background, with no window: its icon (see `menubar`) is there, and the window comes
# with a click on the icon, with the shortcut, or with a folder or a link that is opened with Cursio. The first start opens the window whatever this says, to show the welcome.
# A Mac's key: a PC always opens the window. The row `Window on launch` of Settings, General, is this key.
# show_window_on_launch = true

# What the libraries under the window say that the window's own log (window.log, in the folder of the logs) keeps: "off" keeps none of it, and "error", "warn" and "info" keep what is said
# at that level and at the more serious ones. What a library says is made safe first (a quotation, a path, an address and a long token are left out), and the file stays within 256 KB.
# The row `Log level` of Settings, Diagnostics, is this key.
# log_level = "off"

# Whether the list of what goes on (the funnel at the foot of the vertical tabs) also keeps a tab where a program that is no
# agent has the front of the shell, while it runs, and a tab whose program ended until you have seen it: it was in front
# for a moment, or you clicked its row. Off: the list is the agents and what rang, as it always was. What you have seen is
# kept by the window and not when it closes.
# activity_idle = false

# Whether a tab of that list where more than one pane is busy (an agent in it, a pane that rang, a program that runs) is
# listed as its name with one quiet line under it for each busy pane: a dot, what the pane is, and how it stands. A press
# on a line picks the tab and gives that pane the keyboard. On, as the list starts in a window of yours: every process of a tab is shown.
# false: a tab is one row, and the pane that speaks for it is its second line. The full list, with the funnel not lit, has a line
# for each tab either way.
# activity_each_process = true

# When the icon of a tab shows its colour, in the strip, the list of tabs and the overview: "always" (as agent_icons
# says), "active_panes" (only the pane that has the keyboard in the tab in front), "active_tabs" (every icon of the tab
# in front) or "never". An icon with no colour is the quiet tile with its picture in a muted grey; a tab of several panes
# is a stack of such tiles. agent_icons is "plain" (every logo in the colour of the text, which is the look when the file
# says nothing) or "colour" (the logo of each agent in its own colours). It says how colourful an icon is when it shows,
# and "plain" has no colour to take away.
# tab_icon_colour = "always"

# Which colour the picture on a tab icon is drawn in, where the icon shows its colour: "off" (the icon as it always was: the
# agent's own colours, or the quiet ink of the look), "accent" (the accent of the look) or "terminal" (the text colour of the
# Terminal). The colour is moved towards the text only as far as it takes to be seen on the tile. It tints the pictures on the
# tab icons of the strip, the list and the overview, and nothing else: the head of a pane is not one, a colour or a picture
# that was chosen for a pane stays, and where tab_icon_colour takes the colour away the icon is the quiet tile with a muted
# picture. Settings, Appearance, "Tab icon tint" writes it.
# tab_icon_tint = "off"

# How many pane icons a tab shows at the most, from 1 to 5: a tab of more panes draws this many cards, the pane in front and the
# rest behind it, and says "+N" for the panes that have no card. 3 is the stack that a tab has always had. The strip, the
# pinned tabs and the cards of the overview have room for all five; the list of tabs at the side has room for three and shows
# no more, whatever this says. Settings, Appearance, "Tab icon count" writes it.
# tab_icon_count = 3

# Whether the tabs of the strip along the top stretch to share the room between its left end and the buttons, all of one
# width, from the least a tab has to its most. Off: a tab is as wide as its name needs. The list of tabs at the side has no
# strip, and this changes nothing there.
# tabs_fill = false

# How a tab, and the head of a pane, draws a pane that has no agent in it: "drawn" (the picture of the program that runs in
# it: cargo, node, git, an editor ...), "plain" (one quiet prompt for all of them), "themed" (the picture of the program,
# in the accent of the look) or "ink" (the picture of the program, in the text colour of the Terminal). An agent's own icon,
# and a picture or a colour that was chosen for a pane, are left as they are.
# shell_icons = "drawn"

# What stands behind the Threads: "glyphs" (a field of letters and digits in the
# quietest ink, re-rolled over time, in which soft patches light and travel while you are at the window; they take the
# agent's own colour when agent_icons is "colour" and a brighter grey when it is "plain"), "off" (the plain ground), or the
# key of a scene that a plugin gives ("plugin-id/scene-id"; the key stays as it is written while that plugin is off, and the
# Thread has the field of letters for as long). A scene stays behind a Thread that has messages in it, under a stronger veil;
# the letters are for an empty Thread only. A project may have its own (see below). It rests after twenty seconds without a
# key, the pointer or a scroll, and a window asked for less motion draws the letters not at all and a scene as a still picture.
# thread_background = "glyphs"

# How the icon of a file is drawn in the Files tree and in the Changes list: "calm" (the quiet grey of the row, as it always
# was) or "colour" (tinted by what the file is: Rust, Python, Markdown, a lock file ..., and a folder called src, docs, tests
# or assets). In "colour" the Changes list also shows the icon before each name; in "calm" it has none.
# file_icons = "calm"

# Bot avatars use muted colours ("plain") or their original colours ("colour"), independently of agent_icons.
# bot_icons = "colour"

# Whether the Files panel lists what git leaves out: node_modules, target, build output, anything a .gitignore names.
# true (the default) lists them among the other files, a little quieter, and reads a folder of them only when it is opened;
# false leaves them out. The folder .git and the file .DS_Store are never listed. Settings, Projects has the switch Show ignored files.
# show_ignored_files = true

# Whether holding Cmd for a moment (0.7 s, as in Rex Beta) shows a number on the first nine tabs, in the strip and in the list at the side:
# the number is the key that goes to the tab, Cmd 1 to Cmd 9 (the ninth is the last tab where there are more than nine). The
# numbers go when Cmd is let go of or another key is pressed. true (the default, as in Rex Beta) shows them; false: nothing is
# drawn on a tab for Cmd.
# tab_numbers = true

# Whether the icon of a tab that is not in front hops (a rise of 3 points over 0.7 s) while its agent asks or has ended its turn
# and you have not looked, and again every 3 seconds until you do. Nothing hops where motion is not wanted. Off: the icons stay where they are.
# tab_bounce = false

# Whether a tab draws the mark of how its agent stands: the dot at the corner of its card (at work, asks, failed, finished
# and not looked at) and the turning dots of a tab at work. true (the default) is how a tab has always been; false takes the
# marks off every tab, in the strip and in the list at the side, and off the chip of a project that is folded. The head of a
# pane keeps its own mark. The palette's "Hide Activity in Tabs" and "Show Activity in Tabs" and Settings, Appearance,
# "Tab status" write this.
# tab_status = true
# Whether the tabs of the strip say in words how their agents stand: a capsule after the tab's name with the word (Working,
# Needs you, Done), and, when the agent of a tab that is not in front starts to wait for you, the line it waits with in the
# place of the tab's name for five seconds, in the window you are in (a line the same pane told less than thirty seconds
# ago is not told again). true (the default in a window of your own) or false: the tabs show their names and their marks. A window that a script drives has it
# off. Settings, Appearance, "Tab status" writes this, together with tab_status.
# tab_words = true

# "vertical" or "horizontal": where the tabs are. "vertical" is the list down the left side of the window, where each tab
# says how its agent is; "horizontal" is a strip of tabs along the top. Without this key a window of your own has the list.
# Settings, Appearance and the palette write it.
# tabs = "vertical"

# "never", "auto" or "hidden": with "auto" the tabs hide until they are needed. The list of the vertical tabs is not drawn beside the
# panes: it comes over the panes, as a drawer, when the pointer is at the left edge of the window (the right edge when the
# list stands at the right), and goes when the pointer has left it. A key, the tab button and a swipe still bring it and put it
# away; with "auto" the swipe is on by itself. The strip of the horizontal tabs is not drawn: it comes when the pointer is at
# the top edge of the window (in the bar's row, where it stands) or at the bottom edge (over the panes, when the strip stands
# at the bottom), and goes when the pointer has left it; the key of the tab button brings it by hand. It does not change `tabs`.
# "hidden" hides them the same way but the pointer at the edge brings nothing: the palette's "Reveal the tabs" shows them for about three
# seconds and they go by themselves (a pointer that comes into them keeps them until it has left); the View menu's "Show or Hide Tab List",
# F6 for the list and a swipe bring them and keep them, and Escape, a press in a pane or the same line of the View menu put them away.
# Settings, Appearance, `Tab list` writes it ("Always" is "never", "On hover" is "auto", "Hidden" is "hidden").
# tabs_hide = "never"

# "left" or "right": which side of the window the list of the vertical tabs stands on. "right" puts the list, its drawer, its swipe and its
# resize edge at the right edge; the traffic lights stay at the left with the bar, and the Files and Changes panel goes to the left of the panes
# (and its button in the bar with it), so that each edge has one sidebar. Each side keeps the width you gave it. It does nothing with the tabs along
# the top. The palette's "Put the tab list on the right" and "Put the tab list on the left" and Settings, Appearance, "Tab position" write this.
# tabs_side = "left"

# How many seconds the programs of a tab you closed stay alive, with no window showing them: Reopen Closed Tab within that time brings back the same running programs, with their
# screens, where the tab was. After that, or when the server that held them has ended, they are ended and Reopen starts new ones in the same folders. 600 (ten minutes) is the
# default and a day is the most; 0 ends a tab's programs as it is closed, as it always did. A program that ends by itself in the meantime is not kept. It is read when a tab is closed.
# closed_tab_keep_secs = 600

# How big the text of the sidebar's rows is, in points: 11 to 15. It sizes the titles of the tabs of the list and of the sessions; the line under a title is two
# points smaller. Without this line the size is the system's: System Settings, Appearance, Sidebar icon size (small is 12, medium is 13, large is 14).
# Settings, Appearance, "Sidebar text size" writes this, and stepping back onto the system's size takes the line out again.
# sidebar_text_size = 13

# "top" or "bottom": which edge of the window the bar of the horizontal tabs stands at. "top" is the bar's row along the top, with the strip of tabs
# beside the traffic lights. "bottom" makes the whole bar, with its tabs, the project and the buttons, the last row of the window, under the panes: the top keeps
# the room of the traffic lights and nothing else, and the new-tab button, the folded tabs and dragging a tab work as at the top. It is read when the tabs
# are "horizontal" and does nothing with the list of the vertical tabs (a window of Windows keeps its bar along the top). The palette's "Put the tabs at the bottom" and "Put the tabs at the top" and Settings,
# Appearance, "Tab position" (Top, Bottom, Left, Right) write this.
# strip_at = "top"

# "session" or "needs_you": how the list of what goes on (the funnel at the foot of the vertical tabs) is put in order. "needs_you" puts
# what needs you first, as the list starts in a window of yours: what asks, then what failed, then what finished and was not looked at,
# then what works; tabs in one state stay in the order of the tabs. "session" is the list as it was: the tabs in the order of their
# sessions, under their projects. A right press on the funnel opens its menu, Group by, which writes this. With the funnel not lit every tab is listed as it was.
# eye_group = "needs_you"

# "tabs", "updated", "created" or "title": how the tabs of the list at the side are put in order. "tabs" is the list as it always was: the tabs in the order you put
# them in. "updated" puts the tab that something happened in last first, "created" the tab that was opened last first, and "title" goes by the names, A to Z. The
# projects keep their headings and the tabs are put in order under each; the pinned tabs stay the first group. A right press on the funnel opens its menu, Sort by,
# which writes this. The strip along the top is not changed.
# list_sort = "tabs"

# Whether a Thread that you start where no project is (the home folder, or no folder) works in a folder of its own, made for it under the scratch folder of Cursio's
# data folder, so that nothing it writes lands in your home folder. true (the default in a window of your own) or false. The line "Turn into project" in the menu of
# the tab makes that folder a project; a Thread that you close having said nothing takes its empty folder with it. A window that a script drives has it off. Settings, Agents, More has
# the switch Scratch folder.
# scratch_threads = true

# "title" or "with_model": what a row of a Thread says in the list of the vertical tabs and in the Sessions panel. "title" is its name alone, one
# calm line. "with_model" adds one quiet line under the name: the agent and the model it runs on, as in "Claude Code, Sonnet 5.5". The rows of a
# Terminal, the rows of the list of what goes on (they have their own second line) and a row that shows a line of tab_facts do not get the line. Settings, Appearance,
# "Model under Threads" and the commands "Show model under Threads" and "Hide model under Threads" of the palette write this.
# list_rows = "title"

# "standard" or "reversed": the order of the buttons at the head and at the foot of the list of the vertical tabs. "standard" is as it
# always was: the head from the button that puts the list away to the search, the foot from the funnel to the plus (a list at the right
# edge is the mirror of the head). "reversed" turns both rows round. The buttons are the same ones; only their order moves. Settings,
# Appearance, "Button order" writes this.
# list_buttons = "standard"

# "hand", "recent" or "created": the order the projects stand in in the list of the vertical tabs and in the menu of its projects chip. "hand" is the order of
# their first tab, which dragging a heading changes, as it has always been. "recent" puts the project you worked in last first, "created" the project whose folder
# is the newest (a folder that the system does not say a time of comes after the others). The pinned tabs stay first and the tabs that are in no project stay last.
# Settings, Appearance, "Project order" writes this.
# project_order = "hand"

# The buttons of the bar over the panes, and of the head of a pane, that you hid: lists of ids (Settings, Appearance, Buttons and Customize
# View in the View menu write them). A hidden button is a line, with its key, in the `...` menu. Not written, the bar hides "bar-board"
# (the board comes back with its number while something waits; "tabs-layout" and "bar-new-task" are no buttons now, and an id of either in the list is kept and does nothing) and the head hides "pane-zoom", "pane-split-right",
# "pane-split-down", "pane-float" and "pane-switch" (the switch between a Thread and a Terminal: its key stays). [] shows every button.
# The funnel in the foot of the list ("side-eye", only what the agents do) is not a choice: it is drawn whenever the list is.
# bar_buttons_hidden = ["bar-board"]
# pane_buttons_hidden = ["pane-zoom", "pane-split-right", "pane-split-down", "pane-float", "pane-switch"]
# Two tools of the head, the pencil that names the pane ("pane-rename") and the one that makes a Terminal new ("pane-reset"), are off until you turn them on in Customize View,
# which writes "+pane-rename" or "+pane-reset" in the list.

# "always", "hover" or "hidden": what the window's top row does, in every layout: the traffic lights, the window's buttons and, with the tabs along the top or the foot, the strip.
# "always" draws it all the time and it takes its room. "hover" draws none of it at rest and gives its room to the panes and the list, which begin at the window's top edge; the row comes
# over them, moving nothing, while the pointer is in the top row of the window, and goes when the pointer has left that row and the 12 points under it. "hidden" brings it only when you
# ask, with "Reveal toolbar" in the palette. A window in full screen or under 700 points wide keeps "always". Settings, Appearance, has the row "Toolbar" for it. The older key
# chrome_when_list_away ("always" or "hover") is still read when this one is missing, and means the same.
# chrome = "hover"

# The command palette (Shift-Command-P) starts coding agents in a new tab, or
# beside the current pane with Command-Return. The usual ones (claude, codex,
# gemini, opencode, cursor-agent, aider, amp, droid, crush, goose) are listed
# when they are installed. Set this to false to list only your own, below.
# builtin_agents = true

# Whether an agent may bring a tab to the front of the window (`cursio tab go`, `cursio tab new --focus`). Off: an agent
# can open a tab, and you get a note with a Go button; it never moves you. (A key of its own: [agents] cannot be a table,
# it is the list [[agents]] of your own agents.)
# agents_may_focus = false

# Whether a Thread that stopped at its agent's limit goes on by itself when the limit resets: it says `continue` and a line in the
# Thread says that it did and when. Only where the agent said exactly when the limit resets, and not for an agent that does
# everything without asking or may do more than it could at the stop. Your own message, Stop, another account or closing the window
# cancels it. Off: you are told (Settings, Notifications) and you press Continue.
# limit_go_on = false

# Whether OpenCode, omp and Pi, which have no fence of their own, start inside one on a Mac: they and everything they start can write
# only in the folder of the start (or the git project that holds it), the git folder of its Worktree, their own folders and the temporary
# folders, and cannot read ~/.ssh, ~/.aws, ~/.gnupg or the keychains. The network stays open, so a push over ssh and a tool that keeps
# its cache in your home folder can fail. A start is as much as its words ask for, fenced or not. Off: they start as they always did
# (Settings, Agents, More, "Fence agents"). Each computer reads its own file, and one that is not a Mac never fences.
# fence_agents = false

# Whether every bar of a plan's limits says how much is left (58% left, the bar as full as what is left) and not how much is
# used. The windows, when they reset and the colour of a bar do not change. Off: the bars say what is used (Settings,
# Agents, "Show what's left").
# limits_left = false

# Whether the Thread of an agent says once, in a plain line, that a window of its plan (the 5 hours, the week or the month) is 80
# percent used, before the limit is hit. Once for each window: the next five hours are told again. Off: nothing is said until the
# limit is hit (Settings, Notifications, "Limit warning").
# limit_near = true

# Whether closing a tab or a pane asks first where something runs in it: an agent that works or waits for an answer, a program in
# front of a shell (a build, a server, an editor) or a command that an agent left going. The card offers "Stop and close" and, where
# the session server can keep it for a while, "Close and keep running" (`closed_tab_keep_secs`). A shell at its prompt, a Thread that is idle
# and a pane whose program ended close at once. Off: the close is made at once and a line at the foot says what became of what ran.
# A pinned tab is asked about whatever this says (Settings, General, "Ask before closing").
# ask_before_close_running = true

# Whether taking the pin off a tab asks first: the same press again unpins it (Settings, General, "Ask before unpinning").
# ask_before_unpin = false

# Whether Archive on a row of the Sessions panel asks first: the same press again puts the session away. Off: it is put away at once,
# and a line says so, with an Undo (Settings, General, "Ask before archiving").
# ask_before_archive = false
# Whether the foot of the tab list says, in one quiet line for each agent that has told its plan, how much it has used: a small meter
# and the two windows that press most. An agent that has told nothing has no line there; its Thread says how it stands under the field.
# Off: the foot is the funnel and the buttons alone, and a Thread says the plan of its own agent under the field (Settings, Agents,
# "Limits under tabs").
# limits_in_list = true

# Whether a Thread that has been quiet for a while and holds a large part of what its agent can read offers to compact it: one card
# over the field with Compact and Not now, once each time the Thread goes quiet. Nothing is sent until you press Compact. Off: the
# Thread never offers (Settings, Agents, More, "Offer to compact").
# offer_compact = true

# The profile that New Thread starts (Settings, Agents, Profiles, "New Thread starts with"): the name of a [[profile]] below, and
# with it that profile's agent, model, effort and mode. Left out, or a name that no profile has, a new Thread is the agent that was
# used last.
# default_profile = "Review"

# The master switch of remote control: whether a program in a pane may reach into the window at all. On leaves each of the
# settings it covers as you set it. Off shuts all of them together, whatever they say: no agent may bring a tab to the front
# (agents_may_focus), no agent may start agents ([orchestration] enabled), and the agent of a Thread is given none of Cursio's
# tools (chat_tools, [tools] set). A request that is shut is refused in the words used when its own setting is off. Your own
# words for each setting stay in the file, and turning this back on gives them back.
# remote_control = true

# Whether the note at the start of a session, and the built-in skill, ask an agent to name its own tab (`cursio name`: two to
# four lowercase words joined by hyphens) while it handles the first request that names the work. Off: agents leave the names
# of the tabs alone. A name that you typed in the strip is never replaced, on or off.
# agents_name_tabs = false

# Whether a switch of the agent in a Thread (the agent's row in the model's menu) says the pointer to the hand-off brief to the new
# agent at once. Off: where the last turn ended well and nothing waits in the field, the Thread shows `Continued with Codex` and the
# card of what was carried, the field is ready, and the pointer goes as the first part of your next message. A turn that was cut (a
# limit, an error, a stop) and words that you had typed and not sent keep the old way. On: every switch says it at once, as it did.
# handoff_starts_at_once = false

# The five lines of the note that tell_agents lets an agent be told at the start of a session, each a key
# of the file only (the settings have one switch for the whole note): where it is (tell_where), when and how to act (tell_act), how to write a plugin (tell_plugins),
# that a question may show a picture (tell_pictures), and that text from another agent is not yours
# (tell_sender). All on is the note as it always was; one off takes only its line out of the note.
# tell_where = true
# tell_act = true
# tell_plugins = true
# tell_pictures = true
# tell_sender = true

# Secure Keyboard Entry (macOS): while it is on, no other program can read what you type into Cursio. This is the
# same switch as the item of that name in the Cursio menu: on keeps it on whenever the Cursio window is in front.
# secure_keyboard_entry = false
# Turns it on by itself while the pane you are in waits for a password (sudo, ssh, read -s) and off when the line
# is done; false leaves it to secure_keyboard_entry alone.
# auto_secure_input = true
# A small lock in the corner of the pane in front while it is on. false hides the lock and changes nothing else.
# secure_input_indication = true

# For a screen share: true puts a mask in place of an email address in a tab's name and of the name of a model that is your own
# (the chip of a Thread, the line under its name in the lists). Nothing that is kept changes. Settings, General has the switch.
# hide_private = false

# Whether the window's width follows the tab list's. On: a list that is put away takes its width off the window, so that the panes keep
# theirs, and a list that comes back gives it again; the window is never asked for less than 480 points, nor for less than 720 points
# less the list's width, and a window that is full screen or maximised is never resized. Off: the window is not resized for the list,
# and the panes take the room it leaves. Settings, Appearance, "Resize with list" writes this.
# window_follows_list = false

# Whether a scroll over the list of the vertical tabs walks the tabs. On: a notch of a wheel goes to the next tab or the one before it, and a trackpad goes one tab for each
# stretch of its travel, from the tab in front; the walk stops at the first and the last tab, and the list does not scroll under the wheel (it follows the tab in front).
# Off: the list scrolls under the wheel as it always did. Settings, Appearance, "Wheel switches tabs" writes this.
# tabs_wheel = false

# Which corner of the panes the strip of the floating windows that are put away stands in: "bottom_left" (along the foot at the left, where it has always stood), "top_left", "top_right"
# or "bottom_right". It is ONE corner for the strip of every tab; at a corner at the top the strip stands under the heads of the panes. Settings, Terminal, "Put-away windows", the
# palette's "Move put-away windows…" and a chip that is let go over another corner of the panes write this.
# put_away_at = "bottom_left"

# Whether the capsule of Back and Forward is drawn: two halves, a chevron that points left and one that points right, in the top bar of the tabs along the top and in the head of the list of the
# vertical tabs. A press on a half goes one place that way, as the keys do (Option-Command-[ and Option-Command-]); a press that is held for a moment lists the places that way instead, the nearest
# first. A half is dim while there is no place that way. Off by default. Settings, Appearance, "Back and forward" and the palette's "Show back and forward buttons" write this.
# nav_buttons = false

# Whether the list of the tabs names only the computers that are connected now. The computer in front and any computer that has a tab in
# the window are listed whether or not they are connected, and one quiet line at the foot of the list says how many are left out. Settings,
# Computers, "Only online" and the palette's "Show only online computers" and "Show every computer" write this.
# computers_only_online = false

# Whether the card that lists what the next key does stands at the foot of the panes while a prefix (keymap_prefix), or the first key of a
# sequence such as "cmd-k>cmd-s" in [keys], is waited for. false draws no card and changes nothing else: the wait is the same and the next key
# still runs its command. Settings, Keyboard, "Key sequence hints" writes this.
# chain_hints = true
# Where ssh finds the keys that it offers to a computer. "system" is what the environment of Cursio says (SSH_AUTH_SOCK), as for an ssh typed in the shell that
# started it. "mac" is the agent that the Mac itself runs for you. "custom" is the socket that ssh_agent_path names. Settings, Computers, SSH agent writes this.
# ssh_agent = "system"

# The socket of the agent that the choice "custom" of ssh_agent names, as in "~/.ssh/agent.sock"; ~/ is the home folder. Left empty, "custom" leaves the environment as it is.
# ssh_agent_path = ""

# The picture of each computer in the lists, one entry for each: its name as written in its [[machine]] table, =, and server, laptop, terminal, globe, bot or zap.
# A computer with no entry has the server. Settings, Computers, the open part of a computer, Picture, writes this.
# computer_icons = ["devbox=bot"]

# The computers that the list of the tabs leaves out, by the name in their [[machine]] table. A computer that has a tab in the window, and the computer in front, stay listed.
# Settings, Computers, the open part of a computer, "Show in the tab list", writes this.
# computers_hidden = ["old-mac"]

# The computers over ssh that the list of the tabs lists, by their names. Empty: every computer is listed. With some names, a computer
# that is left off them is left out of the list with its tabs, and the quiet line at the foot says how many are left out; This Mac is
# always listed. It holds together with computers_only_online. The funnel's menu, under "Computers", writes this.
# computers_shown = []

# The computers over ssh that were disconnected, by their names. The entry stays here, and the window holds nothing of such a computer: its panes are let go of as removing it lets them
# go (what runs there carries on), nothing opens it by itself when the window starts, and nothing asks what its agents do. The list of the tabs has it in the closed section
# "Disconnected" at its foot, with a Connect button that takes the name off and connects. Settings, Computers (Disconnect), the palette and the menu of a computer's name write this.
# computers_disconnected = []

# Whether the palette (the one search, Command-P) opens with the words that were in it the last time, selected so that the first letter you type takes their place. false opens it empty. What is
# kept stays in the open window and is never written to a file. Settings, Keyboard, "Keep palette text" writes this.
# palette_keeps_text = false

# Whether the palette (the one search, Command-P) also lists the panes of a tab that has several, a row for each, found by the name of the pane, its agent, its folder or its project, and listed under # with the tabs.
# false lists the tabs only. Settings, Keyboard, "Panes in palette" writes this.
# palette_panes = false

# [font]
# The family of the panes. Left out, it is SF Mono where this Mac has it and Menlo where it has not; a family named here stays.
# family = "Menlo"
# size = 13
# Where a glyph that the family lacks is drawn from, in order: the symbols of the Nerd Fonts (the powerline arrows
# and the icons of prompts and file lists). Left out, it is the Nerd Font symbols that are installed; [] is none.
# A name that is not installed is skipped. Emoji and CJK come from the system's own list, which follows this one.
# fallback = ["Symbols Nerd Font Mono", "Symbols Nerd Font"]
# Whether the ligatures of programming fonts are formed: -> => != === >= and the like. Left out, it follows the
# family: on for JetBrains Mono, Fira Code, Cascadia Code, Iosevka and their kind, off for Menlo and the rest.
# A ligature is never formed across a change of colour or style, nor at the cursor.
# ligatures = false
# The height of a line, as a multiple of what the panes have always used (1.32 times the size): 0.75 to 2.
# line_height = 1.0
# How thick the strokes of the text are: "thinner" (a step lighter, in the lighter face of a family that has one), "normal" (as the font draws
# it) or "thicker" (a second stroke is laid beside the first, a quarter of a device pixel to its right). Said, it is the whole word. An older
# file may have weight ("light", "regular", "medium", or a number from 100 to 900 in steps of 10), thicken and thin ("off", "light" or
# "strong") instead: they are still read as they always were while this is not said, and Settings takes them out when its row is pressed.
# stroke_weight = "normal"
# The face of the family that the text is set in, by the name a font menu gives
# it: "Regular", "Italic", "Light", "Light Italic", "Book", "Medium", "Bold" ...
# It is the weight and the lean of that face, and said, it wins over the older
# weight. A family without that face is drawn in the nearest one it has.
# style = ""
# How wide a cell is, as a share of the width the font gives it ("110%", or a bare 110) or in points more or less ("+1pt",
# "-0.5pt"): 80 to 130 percent. The text stands in the middle of its cell. 100% changes nothing.
# cell_width = "100%"
# Which faces of the font a program's bold and italic text is drawn in: "both", "bold", "italic" or "neither", and "drawn" for both with the
# ones that a family has no face for made by hand (the text laid twice a little apart for bold, the letters leaned in steps for italic; a
# family that has the faces is unchanged). Both is what has always been drawn; a face that is left out leaves that text in the regular one.
# An older file may have the switch force_styles on for what "drawn" says: it is still read, and Settings takes it out when its row is pressed.
# bold_italic = "both"
# The family that the code of a Thread, its diffs and the files that are previewed are set in. Left out, or empty, it is the family above.
# code_family = ""
# How large that code is drawn, as a share of what it has always been: 70 to 200 percent. 100 changes nothing.
# code_size = 100

# [terminal]
# Lines of history kept above the screen.
# scrollback = 10000
# Whether Option sends Escape-prefixed keys, which is what shells expect for
# alt-b, alt-f and alt-backspace. Turn off to type accented letters with it.
# One side can be Alt while the other types characters: "left" (the left Option
# is Alt) or "right". "auto", which is what a file that does not say gets, is
# Alt except where your layout puts a plain sign such as @ under Option. true
# is "alt" (every Option key) and false is "special".
# option_as_meta = "auto"
# For a PC keyboard on a Mac whose Control and Command keys have been swapped
# (Karabiner): takes the swap back inside Cursio, both for what a program in a
# pane is sent (Control-C interrupts) and for the shortcuts of the window. Read
# when Cursio starts.
# swap_ctrl_cmd = false
# Whether a pane flashes when a program rings the bell. (A bell in a pane
# you are not looking at puts a dot on its tab either way.)
# visual_bell = true
# Whether what you select with the mouse is copied the moment you let go (a
# word with a double click, a line with a triple one). Command-C copies a
# selection either way.
# copy_on_select = false
# Whether the cells that were copied light up for a moment, in the look's accent, so that a copy is seen to have been done. It does nothing
# where the system is asked for less motion.
# copy_flash = true
# What a click on a link in a pane does when the link opens another program (vscode://, slack://, ssh://, mailto: ...): "ask" shows a card with the
# kind and the address and you answer Open, Always open this kind, or Cancel; "always" opens it at once; "never" leaves it as text. Web links and
# files never ask, and javascript: is never opened. The kinds you answered Always for are kept in the layout file, not here, and Settings, Terminal,
# Trusted links lists them with a Remove on each.
# app_links = "ask"
# Where a click on a web link in a pane (http:// and https://) opens it: "system" hands it to the browser of the system, as it always has; "cursio" opens it in a
# tab of Cursio's own Browser (the one tab the window has for it), where a link in a pane on another Computer reaches that Computer's own localhost.
# Settings, Terminal, Web links.
# web_links = "system"
# What a tab and the head of a pane are called while a program in it sets a title of its own (a shell's prompt, ssh, vim and the agents do):
# "shell" shows that title, as it always has; "generated" shows the running program and the folder it is in instead. A name you typed for a
# tab, and one that an agent gave it (`cursio name`), win over both.
# tab_title = "shell"
# Whether the colour of text that a program chose with 24 bits (`38;2;r;g;b`) or from the table of 256 is replaced by the nearest of the
# theme's sixteen colours (the nearest to the eye: distance in Oklab), then corrected for contrast. Backgrounds, the cursor, the selection and
# images are never changed. The minimum contrast below is included automatically while this is on.
# force_palette = false
# Whether text whose colour is too close to its background is lifted so it can
# be read (leaving intentionally hidden text alone).
# terminal_min_contrast = true
# Whether pasting two or more lines when bracketed paste is off asks for
# confirmation first.
# paste_confirm = true
# Whether zsh writes each command to its history file the moment it is run,
# and not when the shell ends (a shell in a pane may live for days). Only the
# panes started afterwards are told.
# history_at_once = true
# Where the commands you ran are read from (Command History, and the grey rest
# of a command), when your shell keeps them somewhere that Cursio could not
# tell: Cursio looks for `HISTFILE=` in your shell's startup files first. A
# `~` and $HOME are put in.
# history_file = "~/.cache/zsh/history"
# Whether the rest of a command is shown, in grey, after what you typed at a
# prompt, from the commands you ran before. Right arrow takes it all, Option
# and right arrow one word.
# suggest = true
# Whether Tab at a zsh or fish prompt opens a list of what the line can be
# completed with (the subcommands of git, the flags of cargo, folders for cd),
# with what each is for: the same words the shell's own completion has, in a
# list you can move in with the arrow keys. Enter takes the one you are on, Esc
# closes it. When the shell has one word or none, Tab is the shell's own. Your
# aliases are known to it in zsh: zsh is asked for them once when Cursio starts
# (a startup file can tell by CURSIO_COMPLETING being set), so that `gco ` is
# completed as `git checkout `. fish is asked without its startup files.
# tab_menu = true
# Whether a zsh, bash or fish that Cursio starts in a pane is made to say where its prompts are and where the
# output of each command begins and ends (the escape sequences iTerm2, kitty and WezTerm hear: OSC 133 and OSC 7),
# which is what Cmd-Up and Cmd-Down, and the blocks, need. It is done with a startup file of Cursio's that reads
# yours first: none of your files is edited, and `cursio doctor` says whether it is on. A shell that already marks
# its prompts is left alone. Only the panes started afterwards are told.
# shell_integration = true
# Whether a pane whose shell says where its commands are (see shell_integration) shows each as a block: a mark in the
# margin that says whether it worked, and, over the first line of one, what to do with it (copy the command, copy or select
# its output). Nothing is shown for a shell that says nothing.
# command_blocks = true
# Whether multi-line prompts (Starship, Powerlevel10k, Pure) of commands that have already run are collapsed into a compact
# single-line header (`❯ <command>` on the left, `cwd · git branch · duration · exit code` on the right), while keeping the
# active prompt in full multi-line fidelity. Needs shell_integration and command_blocks.
# transient_prompts = false
# Whether a command that ran for more than ten seconds, and ended while the window was not in front, is told to you as a
# notification ("Command finished: exit 1"). Needs shell_integration. Programs that run in a pane without a command (an
# agent has its own notifications) are not told of this way.
# notify_commands = false
# How many lines of each pane (the history and the screen, with their colours) the
# session server keeps on disk, in `panes/` in Cursio's folder, readable by you alone.
# They are shown, as they were, in the pane that takes the place of one that ended
# with the server (a restart, a crash). Saved once a pane has been quiet for two
# seconds, and when the server ends; a pane you close leaves nothing. What was
# printed is in it as it was, so 0 keeps nothing and takes away what was kept.
# scrollback_saved = 5000
# Whether the session server keeps a tape of each pane that an agent is in: what the pane printed and the sizes it had, for
# the last hour and at the most 64 MB for each pane, in `tape/` in Cursio's folder, readable by you alone. `cursio read PANE
# --at 10m` builds the screen of the pane as it stood ten minutes ago from it. What you type is never kept, and a pane you
# close takes its tape with it. Off keeps nothing and takes away what was kept.
# pane_tape = true
# How far one turn of the mouse wheel scrolls a pane, as a factor: 1 is as it
# always was, 2 is twice as far, 0.5 half as far (from 0.25 to 5). Option held
# on the wheel scrolls five times as far again.
# scroll_speed = 1.0
# Whether a pane scrolls by the pixel and not a row at a time: a trackpad follows
# the fingers and settles on a row when they stop, a wheel that has notches glides
# over about a tenth of a second to each step. A program that has the mouse or its
# own screen still gets whole rows, and so does a window asked for less motion.
# smooth_scroll = false
# The shape of the cursor of a pane. "auto" is what the program asks for (a shell may ask for a bar at its prompt and an
# editor for a block). "block", "rounded" (a block with soft corners), "bar" and "underline" stay, whatever the program asks.
# A program that hides the cursor still hides it, and a pane that has not the keyboard shows an outline of the shape.
# cursor_shape = "auto"
# Whether the cursor blinks: "off", "on", or "auto" (it blinks when the program asks for a blinking cursor, as `printf '\e[1 q'`
# does). It blinks only in the pane that has the keyboard while the window is in front, is solid for a moment after a key, a
# paste or a move of the cursor, and does not blink at all where the system is asked for less motion.
# cursor_blink = "off"
# The time in milliseconds that a blinking cursor is lit, and then dark: 100 to 2000. 530 is what the panes have always done.
# (An older file may have the word cursor_blink_speed instead: "slow", "normal" or "fast", 800, 530 and 300. It is still read,
# and Settings takes it out when the time is changed.)
# cursor_blink_interval = 530
# Whether a cursor that blinks fades, in over a tenth of a second and out over a quarter, and does not switch. It does nothing while
# cursor_blink is "off".
# cursor_fade = true
# Whether a cursor that jumped, to another row or more than three cells along its own, leaves a short trail of fading cells behind it for a moment
# (160 ms). Off unless you turn it on; where the system is asked for less motion there is none.
# cursor_trail = false
# The look of that trail: "cells" (as it always was), "warp", "sweep", "comet", "blaze", "blaze-tapered", "blaze-no-trail", "rainbow",
# "gradient" or "frozen". It does nothing while cursor_trail is false.
# cursor_trail_style = "cells"
# Whether the cursor has a soft glow in its own colour behind it while it is drawn solid, and the glow brightens for about half a second when
# the keyboard comes to a pane. Off unless you turn it on; where the system is asked for less motion the glow stays and does not flash.
# cursor_glow = false
# Whether the cursor goes from its cell to the next in a smooth move, 50 to 120 ms (the farther, the longer), and does not stand on one and then on
# the other. Off unless you turn it on; a jump of more than three rows, a newline from far along a line, a program's own screen (an editor) and a system
# that is asked for less motion show no move.
# cursor_glide = false
# Whether a trackpad may pull a pane a little past the top of its history and past
# the live screen (24 points at the most) and let it spring back. It needs the
# smooth scrolling above, and a program's own screen is never pulled.
# overscroll = false
# Whether a pane on another computer shows what you type at once, dim and
# underlined, while the link takes more than 80 ms: at a shell prompt that says
# where it is, and in a program once it echoed the first letter you typed. The
# host's own echo takes its place; nothing is shown for a key the program does not
# echo, for a password, for a control key or for a paste. Never on this Mac.
# remote_echo = true
# The room round the text of a pane, in points, from 0 to 48: padding_x is the
# room at the two sides (usually 10) and padding_y the room under the last row
# (usually 6). With under 6 points at the sides there is no room for the strip
# that a command block has, so it is not drawn; a program is told the new size
# once. The Reset padding line of Settings takes all three keys out of this file.
# padding_x = 10
# padding_y = 6
# The older key, one number for both: it sets the sides, and the bottom 2 less,
# as it always did, for each of the two above that is not said. A file that says
# it keeps the room it gave; a file that does not has the usual room above.
# padding = 12
# The lenses over the output of a command block, each a command of the palette: Format JSON output and Show stack trace, listed where
# the pane in front has a block that printed JSON or a stack trace, and Fold or unfold long output, for one longer than two screens. A lens
# starts only when you ask for it. Turning one off takes its command out of the palette and nothing else; a lens that is at work on a
# block keeps the line that undoes it.
# lens_json = true
# lens_stacktrace = true
# lens_long = true
# When the bar over a pane's history is drawn: "automatic" (while the history is moved or pointed at, fading after, as it always was), "always"
# (whenever there is history to scroll) or "never" (the wheel and the keys still scroll).
# scrollbar = "automatic"
# Whether the band round a pane's screen and the head of the pane take the
# colour of a program that paints its whole screen in one (an editor with a
# theme of its own): while it is on its own screen and every cell of the edge of
# the screen has the same background, the pane wears that colour, and its own
# colour is back the moment the program leaves. A screen that is a gradient, or
# whose edge is not all one colour, changes nothing.
# match_program_background = false
# Whether the head of the pane wears that colour with the band. Off, the head
# keeps the pane's own colour while the band follows the program. It does
# nothing while match_program_background is off.
# match_program_head = true
# What the band round the cells of a pane is painted with: "background" is the
# pane's own colour, as it has always been; "extend" carries the colour of the
# cell at the edge of each row and each column out into the band, so that a
# status line or a panel that a program paints to the edge of the screen runs
# on to the edge of the pane, where that suits (a lone cell of another colour
# at the edge is a mark, not a panel, and is left out); "extend-always" carries
# every cell, with none of those checks. The band's four corners stay the
# pane's colour.
# padding_colour = "background"
# Whether the corners of a selection are round. Where the outline of the whole
# selection turns, the corner is round; where one line lies on another it
# stays square.
# selection_round = false
# The colour of a selection's fill and of the selected text, each as "#rrggbb".
# What is not said is the look's own. A colour that does not read is not used:
# the fill has to be told from the pane's colour (1.5 to 1) and the text has to
# read on the fill (2.5 to 1); Settings says so beside the field.
# selection_bg = "#264f78"
# selection_fg = "#ffffff"
# Whether a selection is drawn in the colours of the cells under it: the fill is
# the colour of each cell's text and the text is the colour that cell stands on,
# the way reverse video does it. A colour given above is kept for its part, and
# a cell where the reversed pair would not read has the look's own selection.
# selection_reverse = false
# Whether colours 16 to 255 of a program's 256-colour palette are made from the look in use, as Ghostty's
# palette-generate makes them: the cube is a blend of the look's ground, its six colours and its text, and the
# greys go from the ground to the text. On unless the file says false; false keeps xterm's fixed colours. The sixteen
# of ANSI and a program's 24-bit colours are never changed. This switch is for every look; the next two say it for the
# dark looks and for the light ones alone, and a family that has a key of its own goes by that key.
# extended_palette = true
# extended_palette_dark = true
# extended_palette_light = true
# Whether Insert recent path… lists the paths that the commands you ran named (`cd ~/work/app`, `vim src/main.rs`), after
# the folders your panes are in. Off, it lists the folders of the panes only.
# recent_paths = true
# Whether the last line of a shell's screen stays against the lower edge while the height of a pane is dragged, and the history comes into view
# or goes out at the top by the point. Off, the screen jumps by a row at a time.
# resize_anchors_bottom = true
# Whether the lines glide to their new places, in about a tenth of a second, where a change of height moves them on the screen.
# resize_slides_rows = false
# What a change of width does to the text: off wraps it in its new places at once; cross-fade takes a new width a few times a second while a pane is
# dragged and dissolves the old lines into the new at each.
# resize_rewrap = "cross-fade"
# Display P3 (a Mac only). On draws the colours as the screen's own wide gamut shows them: the colours of the look and
# the 24-bit colours of a program are read as Display P3, as they always were. Off asks the Mac to match them as sRGB,
# the colours of a web page, which look duller on a wide screen and the same on a screen that is sRGB already.
# display_p3 = true
# Smooth resizing. While a pane is dragged to another size (a divider, or the edge of the window) its text follows
# at once. On, the program in it is told the size once the size has stood still for a moment, not every size on the
# way, so that a prompt or a full-screen program draws itself once and not at each step.
# smooth_resize = false
# Option-click moves cursor (Alt-click on a PC). At a shell prompt, a click with the key held takes the cursor of the
# line you are typing to the place you clicked, by pressing the arrow keys for you. Not in a program that has its own
# screen or takes the mouse, and never past the end of the text.
# alt_click_moves_cursor = true
# Where the text of a pane stands when the pane is not a whole number of rows tall (experimental): "top" leaves the spare height under the
# last row, as it always was; "bottom" puts it above the first row, so that the last row keeps its place against the foot of the pane.
# grid_anchor = "top"

# [window]
# width = 1180
# height = 760

# A key that shows Cursio from anywhere, and hides it again. Modifiers and a
# key joined by dashes (ctrl, alt, shift, cmd; a letter, digit, space, grave,
# f1 to f12). With the style "dropdown" the window is a panel that slides
# down from the top of the screen, as tall as the given part of it. With
# hide_on_blur the window goes away by itself when you turn to another app;
# when it is not set, the dropdown does that and the window does not.
# With over_fullscreen the window also comes over an app that has the whole
# screen, on whatever desktop you are in. The system allows that only to an
# app without a Dock icon, so Cursio then lives in the menu bar alone (and the
# menu bar icon is on whatever [menubar] says).
# [hotkey]
# enabled = true
# key = "ctrl-alt-c"
# style = "window"
# height = 0.5
# hide_on_blur = false
# over_fullscreen = false

# An icon in the menu bar. While it is there, closing the window only hides
# it: what runs in it keeps running, and Cursio stays at hand. Set dock to
# false and Cursio has no icon in the Dock either (Settings, General, Show
# app icon: Menu bar only); the icon in the menu bar is then there whatever
# icon says, because it is all that is left of the app to find.
# [menubar]
# icon = true
# dock = true

# Cursio speaks up through the system when something happens while you are
# somewhere else: the window is behind another app, or hidden. (In the
# window, a dot on the tab of a pane that wants a look says it; clicking a
# notification brings that pane back.)
# [notifications]
# enabled = true
# A program rang the bell.
# bell = true
# A program asked for a notification itself, as coding agents do.
# programs = true
# A command that ran at least this many seconds has finished (0 is never).
# finished_after = 10
# A coding agent that was busy has been quiet for this many seconds: it is
# done, or waiting for you (0 is never).
# agent_idle = 10
# The banner of an agent that waits has buttons: Open, and Allow and Deny
# when what it asks is short enough for the banner to say whole.
# banner_buttons = true
# A Thread that stopped because its agent's limit was reached is told of once,
# when the limit resets, with the buttons Continue and Open.
# limit_reset = true
# The tone of the Sound cells stays quiet while a Focus of the Mac (Do Not Disturb, Work, Sleep) is on, as the banners
# of the system do. The Mac asks once whether Cursio may see that a Focus is on; where the answer is no, the tone plays.
# focus_mute = true
# The grid of Settings, Notifications: for each state of an agent (working, needs when it asks you for
# something, error, done) a switch for each way of being told. mark is the dot or the ring on the tab
# (it is always there), banner is a banner of the system (it needs enabled above), badge is the number
# on the Dock icon (it needs dock_badge below; the number adds up what the badge cells say) and sound is a
# short tone, while the window is away. What is written here is what Cursio does without the grid. Of the
# badge cells, error_badge and done_badge are not said until you say them: they are what dock_badge_counts
# below makes them (off with "waiting", on with "waiting_and_done"), and a line here wins over that key.
# working_mark = true
# working_banner = false
# working_badge = false
# working_sound = false
# needs_mark = true
# needs_banner = true
# needs_badge = true
# needs_sound = false
# error_mark = true
# error_banner = true
# error_badge = false
# error_sound = false
# done_mark = true
# done_banner = true
# done_badge = false
# done_sound = false
# How loud the tones of the sound cells are: "quiet", "normal" or "loud". The volume of the system still rules them.
# sound_volume = "normal"
# Which sound each state plays when its sound cell above is on: "tick", "rise", "fall", "bell", "chime", "drop", "knock" or "trill".
# What is written here is what each state always had. Settings, Notifications has a list and a Play button for each.
# working_tone = "tick"
# needs_tone = "rise"
# error_tone = "fall"
# done_tone = "bell"
# Where the line that says what the window just did stands over the panes: "bottom_center" (the foot of the middle),
# "bottom_left", "bottom_right", "top_left", "top_center" or "top_right".
# position = "bottom_center"

# Dictation. Hold the key, say what you want, let go: the words are typed
# into the pane you were in, from any app, even with the window hidden. They
# are not run: that takes Return, which the send setting presses for you. A
# short tap listens on until you pause, or press the key again; in the mode
# "toggle" the key starts and stops. The language is a code such as "en-US" or
# "ru-RU" (left out, the system's), or "auto", which goes by the keyboard in
# use: Cyrillic letters are heard as Russian, any other keyboard leaves it to
# the system's. With on_device the words are recognized
# on this Mac when the language is installed for it (System Settings,
# Keyboard, Dictation) and not sent to Apple. The first use asks the system
# for the microphone and for speech recognition, which it will only give to
# Cursio.app.
# [voice]
# enabled = true
# key = "ctrl-alt-v"
# mode = "hold"
# language = ""
# send = false
# on_device = true
# Words that, said last, press Return and are not typed (Voice Submit Keywords, in Settings, Dictation): "send" makes "run the tests send" type
# "run the tests" and press Return. Case, spaces and punctuation do not count. Empty: none, and only send presses Return.
# send_words = []
# The installed voice that reads a reply aloud when the reply is in its language (Settings, Dictation, Reply voice), by the system's name for it. Empty: the Mac takes the best voice of
# the reply's language.
# speech_voice = ""
# Optional for call replies on Mac. Supply both absolute paths to a trusted local Piper and its
# .onnx voice with a matching .onnx.json alongside. It reads the reply from standard input.
# A missing or failed voice leaves the reply silent. Clear both paths for the system voice.
# piper_binary = ""
# piper_model = ""  # An absolute path or pack:<installed voice id>
# model_idle_seconds = 300
# raw_audio = false
# mic_priority = []
# cleanup_enabled = false
# strip_fillers = false
# cloud_input = { provider = "openai", key_env = "OPENAI_API_KEY" }
# Other providers are elevenlabs, grok and openrouter (also requires model).
# Optional on Mac and Windows. Set the three values below for a trusted local server and opt in
# under Dictation. Sends each call reply to 127.0.0.1/v1/audio/speech on that port.
# Requires raw mono PCM16 LE at 24000 Hz. Overrides Piper and System for calls.
# On failure the reply stays silent. Turn off to restore the previous engine.
# speech_service_enabled = false
# speech_service_port = 0
# speech_service_model = ""
# speech_service_voice = ""
# How fast replies are read aloud: "slow", "normal" (the system's own pace) or "fast".
# speech_rate = "normal"
# How the wave button of a Thread begins a spoken conversation: "hands-free" (it listens as soon as you press Start, and after each reply) or "hold" (you hold the key or the button of the
# strip to talk). The menu of the wave, the gear of the strip and Settings, Dictation, More write it, so the way you chose last is the next one's. Nothing listens until you press the button.
# call_mode = "hands-free"
# Optional. Setting both sends general spoken questions and the previous spoken exchange as text to a trusted
# chat-completions server on 127.0.0.1. The server may forward them. No audio or Thread history is included.
# conversation_port = 0
# conversation_model = ""
# Optional for voice calls with window control. Both settings are required. The server on 127.0.0.1
# receives the spoken task and button titles in the selected window, and may forward them.
# No images, audio, field values or Thread history are attached. Each suggested press needs your approval.
# window_port = 0
# window_model = ""
# Optional on Mac only. Leave off unless you run a trusted local Realtime server.
# Spoken questions send their audio and the previous exchange to 127.0.0.1.
# Check the server's own privacy and costs first. No account keys are sent.
# realtime_port = 0
# realtime_model = ""
# realtime_voice = ""
# Which recognizer hears you: "system" (the one of this computer, and the default) or "local" (a speech model that runs on this computer and sends nothing). Settings, Dictation shows
# "local" only where it was shown to work better than what the system has, and downloads the model only when you press Download there. A "local" that cannot be kept (no model yet, a
# language it does not take) says why: it never goes on with the system's recognizer or a network instead.
# recognizer = "system"
# Keep the sound of a dictation that failed, in memory only, for two minutes, so that Retry in the strip over the field can hear it again on this computer (Settings, Dictation, More). It is
# never saved, sent, put in a message or written in a log, and it goes at once when the dictation is cancelled, tried again with words, or a new one begins. While a Retry runs, the recognizer of
# this computer reads a private copy of it that is removed when the Retry ends. Off until you turn it on.
# keep_failed = false
# Corrected words: what dictation heard and what to type in its place, for one project or for all of them. `heard` is the words as the recognizer wrote
# them (case, spacing and punctuation do not count, letters do), `text` is typed instead, as written. `project` is the folder of the project the entry is
# for, and `machine` the computer that folder is on (left out: this one); with no project the entry is for every project. An entry of the project is
# used before the others, and only whole words of what is said are changed, never a path, an address, code or a Terminal. A Thread's send words and
# a `text` that begins with `/`, `!` or `#` are left alone.
# [[voice_term]]
# heard = "курсио"
# text = "Cursio"
# project = "~/code/cursio"

# The rail: a slim pill of glass at the edge of the screen with a quiet rounded
# mark and a dot for every coding agent that runs in Cursio, wherever it is. A
# ring says how it is (turning: working; breathing: it needs you; still: done
# or failed), and a click opens a card with what it was asked, what it said,
# its screen, the choices it offers, and a field to answer it without going to
# the window.
# Agents say how they are through hooks (`cursio hooks`); for the rest the
# rail goes by their screens falling quiet. The show setting is "auto" (the
# rail is there while agents run and Cursio's window is not in front),
# "always" or "never". The side is "right" or "left"; the pill has a button
# to move it, and one to send it away until another agent needs you.
# On the card, the number keys pick the choices an agent offers (1, 2, 3; y and
# n for a yes or no), the arrows up and down (or j and k) go to the next agent,
# e marks one done as seen, and Esc closes it. An answer picked is sent after
# `undo` seconds, in which Esc takes it back (0 sends it at once). `key` is a
# shortcut that brings the card of the agent that wants you most from
# anywhere, ready for the number keys (empty for none). Agents that you start
# somewhere else (iTerm, the terminal of Cursor or VS Code) are on the rail too,
# under the others, once `cursio hooks install` has put its hooks in them, and
# only when `outside` is turned on: it is off, so the rail is the agents in
# Cursio's own panes. Ctrl-Opt-1 to Ctrl-Opt-9 open the card of the
# first nine tiles, in the order they are drawn, from anywhere; `tile_keys` turns
# them off. Pull the rail away from the edge and let go past the point where the
# trackpad taps, and it stays out when the pointer leaves; pull it again and it
# goes back. `haptics` turns the taps off, and the one of a pane divider that you
# drag to the middle of its panes with them. At rest the rail is a thin sliver
# with one dot on it while an agent asks or has failed. When an agent finishes
# or asks, a small plate with its tile and its name comes out of it for a few
# seconds and goes back, and a click on it opens the card: `peeks` is "briefly"
# or "never".
# [rail]
# show = "auto"
# side = "right"
# undo = 2
# key = "ctrl-alt-i"
# outside = false
# tile_keys = true
# haptics = true
# peeks = "briefly"

# Pointing at the screen. The key dims the screen for you to drag a frame round
# something, an error in another window, a part of a page; let go, and a picture
# of what is inside goes into the pane you are in, as the path of a file (Claude
# Code and others read it as an image). Esc, or a click, takes the frame away.
# With talk on, and dictation allowed, what you say next is typed after the path.
# The first time, macOS asks to let Cursio record the screen; it takes a picture
# of what is inside the frame only, when you let go. The last 30 are kept, in
# ~/Library/Caches/Cursio/points, readable by you alone.
# [region]
# enabled = true
# key = "ctrl-alt-p"
# talk = true

# The window in front, by one key. The key takes a picture of the window that is in front, of any app, and puts it on
# the line of the Thread you are in, with the name of the app and the title of the window. Nothing is sent: you say
# what it is about. It is off until you switch it on in Settings, macOS permissions, which also asks macOS to let
# Cursio record the screen (the one thing it needs). While it is on, Settings does not give its key to another shortcut.
# `text` (off) takes the words that the window shows along with the picture, for the agent to read: that needs
# Accessibility as well, and the fields for passwords are left out. A short tone says that a picture is made
# where a sound of [notifications] is on.
# [capture]
# enabled = false
# key = "ctrl-alt-w"
# text = false

# The quick-entry bar: a line that opens over whatever you are doing, to type a prompt for an
# agent, add files or a picture of the screen, and send it, without bringing Cursio forward.
# The key opens it, and the same key or Esc puts it away; what you typed is kept until it is
# sent. A plain click on the menu bar icon opens it too (menubar_click, below). Modifiers and a
# key joined by dashes, as for the window. Empty is no key: the icon, the menu and the palette
# still open it. Option and Space alone ("opt-space") is allowed here, if no other program
# (Raycast, Spotlight, ChatGPT) has taken it.
# [quick_entry]
# key = "ctrl-alt-q"

# The quick terminal: ONE terminal in a panel over whatever app is in front, a full-screen
# one too, put away by the same key or a click on another window with its shell still alive.
# It is off until you turn it on, and its key is its own (the window's, [hotkey], is another
# thing): none until you set one, and the palette's "Show quick terminal" works without it.
# display: where it opens, "mouse" (the display with the pointer), "window" (the display of
# the app in front) or "menubar". edge: "off" (in the middle) or "top", "left", "right",
# "bottom" (against that edge). width and height: percents of the display, 20 to 100; left
# out, they are what the edge starts with (half each way in the middle, the whole width and a
# fifth of the height at the top or bottom, a fifth of the width and the whole height at a
# side). hide_on_blur puts it away when you click another window; hide_during_sharing leaves
# it out of screen sharing, recordings and screenshots.
# [quick_terminal]
# enabled = false
# key = ""
# display = "mouse"
# edge = "off"
# width = 50
# height = 50
# hide_on_blur = true
# hide_during_sharing = false

# What the agents used, in the panel of the sessions: tokens a day and in each
# project, over the last week. In money too, if you give the prices (per million
# tokens, for what a model is given new, what it writes, and what it reads again
# from its cache): they change, so Cursio does not guess them. An amount is
# shown only when every agent that was used has a price.
# [usage]
# currency = "$"
# claude = { fresh = 3.0, out = 15.0, cached = 0.3 }
# codex = { fresh = 1.25, out = 10.0, cached = 0.125 }

# What Cursio's tools may do for an agent that is given them (Settings, Agents,
# or `cursio mcp install AGENT`). "panes": run agents in Cursio's panes, and
# use a browser of Cursio's own, which has nothing of yours in it. "look": the
# same, to look at only; nothing is typed or clicked. "screen": the two, and the
# screen as well: pictures of windows, the mouse, the keyboard (macOS asks to
# allow it the first time). An agent has what it was given until it is given
# them again (Update, in the settings).
# [tools]
# set = "panes"

# Programs that are agents though Cursio does not know them by name: the rail
# follows them, and tells when they want you, as it does the ones it knows.
# (Cursio notices a program that looks like an agent, and offers to add it
# here: the chip in the pane's header, Track as an Agent in the palette, or
# the settings.)
# agent_programs = ["my-agent"]

# The agents that are started over ACP, so that Cursio knows exactly how they
# stand (what they ask, what they do), in a screen of its own: a thread. The others
# are started as they are, in their own screen. Either way the other form is a key
# away (Alt-Enter in the palette), and an agent in a pane can be switched to it.
# (The settings, Agents, turn them on.) omp is a thread unless `own_screen_agents`
# has it.
# acp_agents = ["Cursor Agent", "Gemini CLI"]
# own_screen_agents = ["omp"]
# Whether the agent of a thread is given Cursio's tools (the panes, the browser: the
# Tools settings, above, say which) when the thread begins, through the thread itself
# and for that thread alone. Not said, a thread gets the level of `[tools] set`
# ("panes" by default). "none": no tools. "read": the panes and the browser, to look
# at only. "panes": the panes and the browser. "all": those and the screen. A thread
# that is running keeps what it began with. (The settings, Tools, switch it on or off.)
# chat_tools = "panes"
# Whether a thread tells its agent where it runs: a short paragraph, given to Claude Code and Codex as the system
# prompt of the session, which says that the agent is in Cursio, with other panes beside it, and which of Cursio's
# tools it has. "on" (the default) or "off" (none is sent). It is read when a session begins or is gone back to; an
# agent that does not take a system prompt is never sent one. (The settings, Tools, switch it.)
# client_prompt = "on"
# Whether a reply may draw a visual: a block whose language is "visual" holds one page of HTML that an agent drew (a
# chart, a mockup, a demo), shown in the Thread in a view that has no network, no files and no clipboard. false (the
# default): the block stays code, and Claude Code and Codex are not told of it. (The settings, Agents, More, switch it.)
# draw_visuals = false
# Whether a thread of Claude Code asks for a summary of each thought, so that the Thought rows of a thread have text: recent Claude
# models send a thought with no text unless asked. false (the default): nothing is asked and Claude Code thinks as its own settings say.
# true: new threads ask for adaptive thinking with summaries. A MAX_THINKING_TOKENS or CLAUDE_CODE_THINKING_DISPLAY that you set in
# your environment stands over it. (The settings, Agents, Claude Code, switch it.)
# thinking_summaries = false
# Whether an agent that asks to go into Plan mode is answered yes for you, with no card to answer: the Thread says
# "Switched to Plan mode" instead. false (the default): you are asked. It is only ever for a request that lets the agent
# do no more than it may now; leaving planning, and any mode that would let it do more, still asks.
# (The settings, Tools, More, switch it.)
# agents_may_switch_mode = false
# Whether the empty Thread has a quiet line of tips under its field: one tip of Cursio at a time (a key, a command, what a / or an @ in the
# field opens), in the faintest ink, changing by itself, with a cross that sends it away. true (the default) or false. It is only ever under
# the field of a Thread that has said nothing, and where the pane has room for it. (The settings, Agents, More, switch it; the cross writes false.)
# show_tips = true
# Whether the head of a Thread says where it works: the folder and the branch (a press on them shows the Branch view), with the dot of the pull request after them. true (the
# default) or false; off leaves the rest of the head as it is. (The settings, Agents, More, switch it.)
# show_status_bar = true
# What the plus of the bar, the New Tab key (Cmd-T), the first button of the window with no tab open and
# the first tab of a window with nothing saved start: "thread" (the default; a Thread, with the agent
# that you used last in the project, and the agent is chosen in the Thread) or "terminal" (a plain shell,
# as before). The other one has its own key and its own line in the menus: New Terminal is Option-Cmd-T,
# New Thread is Option-Cmd-N.
# new_tab = "thread"
# The program that a new Terminal pane runs in place of your login shell (New Terminal, Option-Cmd-T, the
# Terminal line of the plus menu, the Terminal button of the window with no tab, and New Tab and the first
# tab of a window with none to restore where new_tab says terminal). It is a program and its words, split as a shell splits them (spaces, single and double
# quotes, a backslash, a ~ at the start of a word) and started as they are: no shell reads them, so $HOME,
# a semicolon and a pipe are only letters. Empty is your login shell. A program that is not found, a text
# that is too long or a quote that is never closed starts your login shell and says so in one line. A Thread,
# a split and a restored tab are not changed. An example of a text that runs is fish -l.
# terminal_command = ""
# What this Mac is called in the list of tabs and on the Computers page of the settings, in place of This Mac. Only
# this Mac's own name changes: a computer that you added keeps the name you gave it, and a window with only this
# Mac in it shows no heading. It is one line, cut at 40 letters. Empty is This Mac. An example is Studio.
# this_mac_name = ""
# Your own instructions to every agent, up to 4,000 characters: a language to answer in, a habit to keep. Claude Code
# and Codex are given them with the instructions that Cursio gives them; every other agent gets them as a note with
# your first message of a Thread. A Thread that is at work already is not told again. Empty adds nothing. (The
# settings, Agents, More, set it.)
# custom_instructions = ""
# Whether a thread shows what the agent thought, as one line for each thought (`Thinking` while it
# is written; after it, the title that the thought gave itself and how long it took, `Mapping the
# loader 4s`, or `Thought 4s` where it had no title; press the line to read the words). false shows
# none of it: the thoughts are kept in the session, and true shows them again. (The settings,
# Agents, More, say it with the one word "no-thinking" of thread_calls, below, which wins over this
# where it is there, and take this out of the file when that choice is pressed.)
# show_thoughts = true
# How a thread sets the work of a turn while the agent works. "grouped": a run of two or more
# thoughts or calls with nothing said between them is one closed line that counts them (`Explored 4
# files, ran 1 command`), the count changes in place, a press opens the rows, and nothing folds when
# the turn ends. "every": a row for each call, open while the turn goes on and folded into one line at
# its end. "diff-focus": as "every", with an edit open to its diff, and nothing folds when the turn
# ends. "detailed": as "diff-focus", with a command open to what it printed. What the agent says
# between two calls ends a run any way. Three words more say which rows a thread has at all, and
# set the calls that are left as "grouped" does: "quiet" (a call that worked has no row, as "worked"
# of hide_calls), "no-thinking" (the thoughts have none, as false of show_thoughts) and "answers"
# (no call has a row and no thought has, as "answers" of hide_calls). Where thread_calls has one
# of the three it wins over those two keys. (The settings, Agents, More, choose it, and take the
# two out of the file. A window that a script drives has "every" where this says nothing.)
# thread_calls = "grouped"
# Which calls a thread leaves out of its rows. "none": every call has a row. "worked": a call that
# ended well has none (one that is at work, that was stopped or that failed keeps its row). "all":
# no call has a row. "answers": as "all", and the thoughts have none either, so that what the agent
# says and what you say is what is left. A call that failed or that asks is never left out. The
# session keeps every call: "none" brings the rows back. (The settings, Agents, More, say it with
# the words "quiet" and "answers" of thread_calls, above, which win over this where they are
# there, and take this out of the file when that choice is pressed.)
# hide_calls = "none"
# Which key sends a message from the field of a thread. "return": Return sends and Shift and Return
# begin another line. "command-return": Command and Return sends (Ctrl and Enter on a PC) and Return
# begins another line, for messages of several paragraphs. (The settings, Agents, More, choose it.)
# send_with = "return"
# What the key that sends does while the agent works. "queue": the message waits in the strip over
# the field until the turn ends. "steer": it goes into the turn at once, where the agent takes a
# message into a turn (the others queue it). With Return as the key that sends, Command and Return
# does the other of the two. (The settings, Agents, More, choose it.)
# send_while_working = "queue"
# What Send now does with a message that waits in the strip while the agent works. "interrupt": the
# turn is stopped and the message goes first, as a turn of its own. "steer": it goes into the turn at
# once, where the agent takes a message into a turn (the others stop the turn). (The settings,
# Agents, More, choose it.)
# queue_send_now = "interrupt"
# How wide the column of a thread is at most. "normal": 780 points, as it has always been.
# "narrow": a little narrower, for shorter lines. "wide": no cap, the messages and the field are as
# wide as the pane. (The settings, Agents, More, choose it.)
# thread_width = "normal"
# Whether long lines of code blocks and of diffs wrap to the next line.
# false: they scroll along, as they always did. What a command printed always wraps, whatever this says.
# (The settings, Agents, More, switch it on or off.)
# wrap_code = false
# How big the words of the agent are in a thread, apart from the window. "normal": 15 points, as it has
# always been. "small" and "large" are a step under and a step over; your own messages, the code and the
# field keep their size. (The settings, Agents, More, choose it.)
# thread_text = "normal"
# Whether the empty field of a thread offers the next message in grey, the words that the agent thinks you
# write next, once its turn has ended: Tab takes them into the field. false shows none, and Tab does what it
# always did. (The settings, Agents, More, switch it on or off.)
# suggest_next = true
# Whether a card with the message that an answer is for sticks to the top of a thread while you read that
# answer. false shows none. (The settings, Agents, More, switch it on or off.)
# sticky_prompt = true
# Whether the agent's list of to-dos sticks to the top of a thread, under that message. false leaves the
# list out of the thread. (The settings, Agents, More, switch it on or off.)
# sticky_todos = true
# Whether a thread shows a small card of the windows the agent looks at while it works with a computer, from
# the pictures its own calls bring (Cursio takes none itself). false shows no card, and the rows of the calls
# show their pictures as before. (The settings, Agents, More, switch it on or off.)
# computer_card = true
# Whether the field of a thread draws a wavy line under the words that the system's own dictionary calls wrong
# (the languages you chose in the system). Nothing is sent anywhere. Words of code, names and words with
# digits are left alone. The menu of the right button offers the right word for the word under the cursor
# whether this is on or off. (The settings, Agents, More, switch it on or off.)
# spell_check = false
# Whether a thread sends a turn again by itself when the service failed it before the agent said or did
# anything (it was overloaded, or the connection dropped): after about 8, 16 and 32 seconds, with a line at the
# end of the thread that says so and a Stop, and the card that it has now once the third try fails. A login,
# a limit, a refusal and a turn in which the agent did something are never sent again. false sends nothing
# again; a thread that is open takes it up at its next failure. (A key of the file only: the settings have no switch for it.)
# retry_failed_turns = true
# Whether a thread says, in one quiet line under the turn that opened or pushed to a pull request, how its checks ended: `CI green on #37 · 14
# checks` or `CI failing on #37 · 2 of 14 checks` with a Fix that puts what failed on the line of the agent and asks it nothing until you press
# Send. false shows none of it. (There is no switch for it in the settings.)
# thread_ci_lines = true
# Whether the window starts the adapter of an agent that is slow to answer (Claude Code, OpenCode) while that agent's own
# screen is quiet (OpenCode's as soon as the screen is up), and holds it for a few minutes (OpenCode's for up to half an
# hour), so that switching to its thread does not wait for the start: one for each agent and two in all, asked nothing but
# its greeting, let go of at once when the agent's program or sign-in changes or the window is left. false holds none, and
# every thread starts its adapter when it is opened. (There is no switch for it in the settings.)
# warm_adapters = true
# How long a thread must be quiet before its agent is let go of to save memory: "30m" (the
# default), "10m", or "off". The thread keeps its rows and its session, and its next message
# brings the agent back; an agent that cannot go back to its session is never let go of.
# (The settings, Agents, More, choose it.)
# thread_sleep = "30m"
# What goes along when you switch a thread to another agent from the list of agents (and the default of the
# door of a hand-off): "everything" (the goal, what was asked, the files, the plan and where it stopped),
# "summary" (the goal, the plan and where it stopped, with the uncommitted changes as a git diff) or "plan"
# (the goal, the plan and the to-dos, and nothing of what was said). The door of a hand-off chooses for one
# thread. (The settings, Agents, More, choose it.)
# switch_carries = "everything"

# How the change over the panes (a file in Changes) shows its two versions: "unified"
# (the default: one under the other) or "split" (side by side). The head of the change
# switches it and remembers it here.
# diff_view = "unified"

# Whether the Browser (the page an agent drives with `cursio browser`, shown live in a tab
# or a pane, where you can click and type in it too) comes up by itself when an agent opens
# a page: "auto" (the default; the tab is made behind the one you are in, a note over the
# panes has a way to it, and the keyboard stays where it was) or "manual" (nothing opens
# by itself: "New Browser tab" in the palette, or the tile Browser of a new tab, makes one).
# browser_panel = "auto"
# What the pages you open in the Browser are drawn by: "native" (the default: the system's own
# web view, where your logins stay between runs and a page an agent opens is still shown as
# pictures; it needs macOS 14 or later, and wherever it cannot be shown the Browser draws pictures).
# browser_view = "native"
# The browser that agents use, when you want a particular one: the program of a Chromium
# (Chrome, Chromium, Brave, Edge), or the app that holds one. The card in Settings (Tools,
# Browser) writes it with "Choose a browser" and takes it out with "Use the one Cursio finds".
# Not said, Cursio looks for one: the installed apps, then the programs on your PATH. It is
# looked at before the CURSIO_BROWSER variable, and one that is not there is told, not passed over.
# browser_path = "/Applications/Brave Browser.app"
# What the address field of the Browser searches with when what you type is no address (a phrase, or one word that
# is no host): "duckduckgo" (the default), "google", "bing" or "brave". The words go to that engine's page by https as
# one query, with no account and no cookie; `cursio browser open` and an agent's browser tool never search. Settings,
# Tools, Browser has the row Search engine.
# browser_search = "duckduckgo"
# How far, in percent, a page of your own in the Browser is zoomed when it opens: 100 (the default) is the page as it
# is, from 50 to 300. A tab that is open keeps the zoom it has, and Actual size of a page goes back to this one. The
# system's own pages have it (see browser_view), and the pictures of the agent's browser do not. Settings, Tools,
# Browser has the row Default zoom.
# browser_zoom = 100

# Whether a program in a pane may put text on the clipboard with the escape sequence
# OSC 52: tmux and vim do, over ssh, to copy to the computer you are sitting at.
# "write" (the default) lets it, but only while you are in the pane it runs in: a
# program in a pane behind that one cannot replace what you copied. "off" lets it do
# nothing. A program can never read the clipboard that way: if it asks, it is told the
# clipboard is empty.
# clipboard_osc52 = "write"

# Whether the files of the project an agent works in are kept at the start and at the
# end of each of its turns: a snapshot, as a git commit that no branch has, under
# refs/cursio/checkpoints in the project's own .git (or in Cursio's own store when
# the folder is not in git; your files, your index and your branches are not touched
# by it), so that what a turn changed can be seen apart from what you did, and taken
# back with Undo. It costs a read of the project at the start and the end of each
# turn (a few tenths of a second in a large one) and some space in the store. Threads
# keep them unless this is false; an agent in a terminal pane only when it is true.
# A project with more files or megabytes than these two is given none, and a file
# over 50 MB is left out.
# checkpoints = true
# checkpoints_max_files = 50000
# checkpoints_max_mib = 2048

# Agents that are started as a terminal that speaks the Tern Surface Protocol: omp
# then sends a description of its screen and not the characters, and Cursio draws
# its Ask dialog itself (the rest of the screen is shown as plain text). Not on by
# default: it has only been tried against stand-ins.
# tsp_agents = ["omp"]
# What such an agent describes is drawn by the window (cards, lists, a text field of its own);
# false writes it as plain text into the pane's screen instead.
# tsp_native = true

# Folders whose folders that have a git repository in them are your projects
# before you have worked in them: they are listed in the projects (the chip in
# the bar), together with the ones you did work in. `~` is the home folder.
# (The settings, Projects, add and take them out.)
# project_roots = ["~/Projects", "~/code"]

# Where a task is made: "New task…" in the palette, or `cursio worktree new NAME`,
# makes a git worktree on a branch called cursio/NAME, copies the files a project
# keeps out of git (.env and the like), and starts an agent in it. Left out, a task
# goes next to its project: ~/Projects/app-worktrees/NAME. Set, it goes in
# <this>/app/NAME. `~` is the home folder. A project can say more of what a task
# gets in .cursio/worktree.toml: `copy` (files to copy as .env is) and `setup`
# (what to run in the new folder, once, before the agent starts).
# worktree_dir = "~/Projects/tasks"
# worktree_cow = true
# Your own command for a Worktree: one that runs in the new folder once it is made (after the project's own setup, if it
# has one), and one that runs in it just before it is taken away, by Archive task, Remove worktree, `cursio worktree archive`
# or the clean-up. Nothing runs by default. The Worktree is made and is taken away whether the command ends well or not; what
# it said is kept in a log that the window names (the clean-up, which runs by itself, says none).
# CURSIO_WORKTREE, CURSIO_ROOT and CURSIO_TASK say where it is. Settings, Projects has the same rows.
# worktree_made_command = "npm install"
# worktree_removed_command = "docker compose down"
# What the branch of a new Task begins with: "cursio/" (the default) makes cursio/NAME. A prefix of your own goes
# before the name as it is written ("feature/" makes feature/NAME, "rz-" makes rz-NAME), "" is no prefix at all,
# and one that git would not take in the name of a branch is told when the Task is made. Settings, Projects has
# the block Branch prefix.
# worktree_branch_prefix = "cursio/"
# A Task whose pull request was merged has its Worktree cleaned away this many days after the merge, while
# a Cursio window is open: only what Archive Task calls safe (nothing uncommitted, no commits after the merge,
# not locked, no tab open in it), and the branch stays with its commits. 0 (the default) cleans nothing by
# itself. Settings, Projects has the same switch and number; what it did is in worktree-clean.jsonl in
# Cursio's data folder.
# worktree_clean_days = 0
# A Task whose Worktree has not been used for this many days (used: a commit, a checkout or a reset was made in
# it) has it cleaned away the same way, merged or not, and the window says so once. The same care: nothing
# uncommitted, no commit that no remote has, not locked, no tab open in it; the branch stays with its commits.
# 0 (the default) cleans nothing by itself, and 30 is a month. Settings, Projects has the same switch and number.
# A project may say its own number for this and for worktree_clean_days, in its table below.
# worktree_idle_days = 0
# A merge that a Cursio window makes (the sheet of a Task, the loop of a pull request) asks GitHub for a squash, and
# GitHub makes the message of the commit from the commits of the pull request, with the line that an agent put into
# each of them to name itself as a co-author (Co-Authored-By: Claude <noreply@anthropic.com>). true leaves the lines
# that name an agent out of that message, and a line that names a person stays; false (the default) leaves the
# message as GitHub makes it. Settings, Projects has the switch Drop agent credit. `cursio git pr
# merge` keeps the message as it is.
# merge_drop_agent_line = false
# Caps on the Worktrees of Tasks, with a clean-up that a Cursio window makes by itself every half hour while it is open. `worktree_max_count` is the most Worktrees of Tasks that
# one project keeps, and `worktree_max_gb` the most room that all of them take together, in gigabytes. Over a cap, the Worktree that was used longest ago is taken away, and only
# one that Archive Task would take without asking (nothing uncommitted, no commit that no remote has, not locked, no tab open in it, not used in the last day); one that stays
# keeps the cap unmet. The branch stays with its commits. 0 (the default) is no cap and takes nothing away. What was taken is in worktree-clean.jsonl in Cursio's data folder.
# Settings, Projects has a number for each.
# worktree_max_count = 0
# worktree_max_gb = 0
# Whether a new Task starts with a Worktree: "ask" (the default) starts it with the chip over the field on "New worktree",
# which says where the copy of the project will be made, and a press on the chip keeps the Task in the folder; "always" keeps
# the Worktree on and draws no chip; "never" starts the Task in the folder, with the chip off (a press turns it on for that
# Task). A plain new Thread never makes a Worktree. Settings, Projects has the same row.
# task_worktree = "ask"

# A key that works from anywhere and goes to the agent that has waited for you
# longest: Cursio comes forward on its tab and pane, and a note on the screen says
# which it is ("2 of 3 waiting: Claude Code in api"). What asks you comes first, then
# what finished and you have not looked at, then what failed; the same key again goes
# on to the next, and round to the first. Modifiers and a key joined by dashes, as for
# the window, for example "ctrl-alt-n". Empty (the default) is no key: "Go to the
# waiting agent on any computer" in the palette and in the menu bar menu does the same.
# next_waiting = ""

# What a plain click on the menu bar icon does. "bar" opens the quick-entry bar, a line to type a
# prompt into from anywhere (see [quick_entry]); "menu" opens the menu, as it did before. A right
# click, or a click with Control held, is the menu either way, and Option and click shows or hides
# the window. While dictation listens, a plain click on the icon ends it (with "bar").
# menubar_click = "bar"

# The rail (the pill of agents at the edge of the screen) is on every Space, and beside
# an app that has the whole screen. Whether it is shown over such an app is for macOS to
# say: it is believed to allow that only to an app without a Dock icon, which is what
# over_fullscreen (under [hotkey]) makes Cursio. `cursio rail status` says what the
# system has of the rail. false keeps it on the Space it was brought forward on only.
# rail_everywhere = true

# The number on the Dock icon: how many agents ask for you (a permission, a question, a plan, a
# sign-in), counted once each wherever it is shown, while the window is not in front. false takes
# the number away. With over_fullscreen, the menu bar icon carries the number instead of the Dock.
# dock_badge = true

# What that number counts. "waiting" is the agents that ask for you, as always. "waiting_and_done" adds
# each tab whose agent finished or failed while you were away and that you have not looked at since,
# until you do; the tab in front never counts. Needs dock_badge on. It is the default of two cells of
# the grid ([notifications] error_badge and done_badge): off with "waiting", on with "waiting_and_done";
# a cell that the file says wins.
# dock_badge_counts = "waiting"

# Once a day, when Cursio starts, and when you press Check for Updates (at most once a minute), it asks
# github.com which version of Cursio is the newest: one request for the page of the latest release, made
# by curl, with no version number of yours in it. For each agent you have installed it also asks the one
# place where that agent publishes its newest version (npm, GitHub or the agent's own download page: one
# request each, made by curl) and runs the agent's own --version, one agent at a time, to learn which one
# you have. When a newer one is out the top bar shows a mark. The look installs nothing (the next key is
# the download). false asks nothing and shows nothing; Settings, Updates, More, "Update automatically"
# at Off is the same.
# check_updates = true

# When a newer Cursio is out (the look above found it), Cursio downloads it in the background: the dmg of
# that release and its checksum, two files from the same place on github.com. For each it runs curl twice,
# as the look does (no version number of yours, no account): first for the head of the page, to read where
# GitHub keeps the file, then for the file itself, from a host of GitHub's and no other. This happens only
# while the look is on and never while an agent of the window is at work. The dmg is checked against the
# checksum before it takes its name, kept in Cursio's own data folder (updates/), and shown to you in
# Finder when you ask. The download alone opens, installs and replaces nothing; the key below does
# that, and it is on unless the file says false. false downloads
# nothing and leaves the look as it is; the look turned off turns this off too. A build that holds the
# release's public key first asks for two small files more, in the same way: the release's signed list
# of checksums (SHA256SUMS and SHA256SUMS.sig), and keeps a file only when that list vouches for it.
# When the version that runs is the newest one, it asks for those two files once more, to say in About
# whether this build is the one that was published; that follows the look above, not this key.
# download_updates = true

# Only a build that runs from the folders of its setup (Windows), or from an app that it may replace
# (a Mac), can do this; any other build ignores the key. true, which is what a file with no such key
# gets, lets an update that was downloaded and checked go on by itself: the new version is opened
# (beside the one that runs, or on a Mac in Cursio's own folder), and when it speaks the same language
# as the panes that run, the window cannot be seen (minimized, hidden or behind every other window),
# no agent is at work, asking or running a command, and you have not typed or clicked for three
# minutes, it is started (on a Mac put in the place of the app first), and this window closes; the
# panes and the agents in them keep running. A version that would end the panes still asks first.
# false leaves each step to the card: Update opens the new version and Restart to update starts it.
# Settings, Updates, More, "Update automatically" writes this, at its last step.
# install_updates = true

# Update on the row of an agent (the mark's list, the Agents page) types the agent's own update line, such as
# claude update, into a new tab, and the tab is yours: Cursio never runs an installer that nobody looked at.
# true also presses Return after the line, only in that new tab, which is brought to the front so that you
# see what runs, and only for an agent whose update line is plain words; it never does it where the tab
# cannot be seen. Either way the row says Updating while the line runs and which version the agent is on after.
# agent_update_return = false

# Which releases the look reads. "stable" is the newest release that GitHub calls the latest; it never
# takes a pre-release. "preview" reads the list of the releases and also takes a version that is marked as
# a pre-release; there is no other channel, and no preview exists unless the project has published one.
# update_channel = "stable"

# The one search (Command-P) finds a message by the words that were said in it: Cursio reads the
# sessions that Claude Code, Codex, omp and pi keep on this Mac, and writes the words of them (what you
# and the agent said, not what a tool printed) into one file of its own in its data folder,
# thread-words.index, for you alone (mode 0600). It never leaves this Mac. The number is the most
# megabytes that file may take: the oldest Threads fall out when it is full. 0 builds no index and takes
# the one that was away; Settings, Agents has the same switch.
# search_threads_mb = 64
# The most Threads that may work at once on this computer (a Thread on another computer counts for that one). A message that comes while that many
# work waits in its Thread's Queue and goes when one stops; Send now sends it at once. 0, or leaving this out, is no limit. Settings, Agents has the
# same number.
# max_working_threads = 0
# What a Task may cost, in dollars, for the agents that say what their turns cost. When a Task has cost that much its agent is stopped, and its Thread sends nothing more until you
# press Add, which gives the Task the same amount again. 0, or leaving this out, is no budget. Settings, Agents has the same number.
# task_budget = 0
# Whether the Mac may go to sleep by itself while an agent works. "off" leaves it to macOS; "while_working" stops the Mac's idle sleep
# for as long as any agent is working in the window and for 20 seconds after the last one stops. The display is not kept awake, and
# closing the lid still puts the Mac to sleep. Settings, Appearance has the same choice.
# keep_awake = "off"
# Make the panes of a tab even whenever one opens or closes: a row of three becomes a third each, not a half and two quarters. A divider that you
# dragged keeps its place through a change of focus, a zoom, a move and a pane that opens or closes (the panes beside it are still made even); a
# double click on the divider and Equalize panes (Control-Command-=) let it go, and a restart forgets which were dragged. Off, the shares are what a
# split gives, and Equalize panes is the way to make them even. Settings, Terminal has the same switch.
# autobalance_panes = false
# Fade the panes that do not have the keyboard, so that the one that does stands out without a line round it: "none" (as it is), "surface" (the
# pane's frame, its head and the tone it stands on), "content" (what the program or the Thread shows) or "both". A pane that asks you for something
# never fades. Settings, Terminal has the same row.
# fade_inactive = "both"
# How much of a faded pane is taken away, from 0.1 to 0.8; Settings offers 0.2, 0.3 and 0.6.
# fade_amount = 0.3
# Fade every pane while the window is not the one in front, so that a window that you left is told apart at a glance.
# fade_window_inactive = false
# The line round the pane that has the keyboard (drawn when a tab has several panes). Its colour: "default" (the theme's own faint line, as it has
# always been), "accent", "text", or a colour of the scheme's palette: "red", "green", "yellow", "blue", "magenta" or "cyan".
# focus_border_color = "default"
# How thick that line is: "thin" (one point), "normal" (two, as it is unless you say) or "strong" (three).
# focus_border_strength = "normal"
# How that line goes from one pane to the next: "none" (at once, as it always did), "fade" (it goes out at the old pane as it comes in at the new one) or
# "glide" (it slides from one pane's box to the other's). A window that is set to reduce motion has none of the two.
# focus_border_animation = "none"
# Give that line a rim light: it goes from its colour at the top left corner of the pane to a lighter one at the bottom right.
# focus_border_sheen = false
# Draw the line at all. Off, the pane that has the keyboard looks as the others do; the colour, strength and movement above are kept for when it is on again.
# focus_border = true
# How much of its own colour the line is drawn with, from 0.1 to 1.0; a number outside that is held to it.
# focus_border_opacity = 1.0
# What the panes of a tab stand on: "cards" (every pane is a card, with the window's ground between them, as it has always been) or "sheet" (one surface cut by thin
# lines, with no ground between the panes). Settings, Terminal has the same row.
# pane_surface = "cards"
# How far the lines of a sheet go: "between_panes" (each line ends where the two panes it parts end) or "top_and_bottom" (a line goes on, through the ground above and
# below the sheet, to the edge of the window). It does nothing while the panes are cards.
# sheet_lines = "between_panes"
# Which way the lines of a sheet are pushed from the surface: "automatic" (the faint line of a card: lighter in a dark look, darker in a light one), "darker" or "lighter".
# Each is one solid colour made from the surface. It does nothing while the panes are cards.
# sheet_line_tone = "automatic"
# Give a pane the keyboard when the pointer moves over it, without a click. It never takes the keyboard from a text field, a menu, a sheet or the palette
# (only from another pane), while a menu or a drag is open, while the window is not in front, or from a pane that asks you for something.
# focus_follows_mouse = false

# The editor that "Open in Editor" uses (the palette, the menu of Files, the head of a file that
# is read in Cursio): cursor, vscode, zed, windsurf, sublime, idea, webstorm, pycharm, goland, xcode and
# more (Settings, Projects lists the ones that are installed). A project on another computer is opened
# over ssh (Cursor, VS Code, Windsurf, Zed). Left out, or "auto", it is Auto: the editor that "Open in
# Editor" started last, else the one $VISUAL or $EDITOR names, else the first that is installed. The head
# of a file also takes an app of the Mac (by its name) or a program that runs in a terminal tab, as before.
# editor = "zed"

# The editor that a kind of file opens in, over the one above: a key for each of rust, python, script (JavaScript and
# TypeScript), go, jvm (Java, Kotlin and Scala), swift, c (C and C++) and markdown, with a word as `editor` has it. A kind that is
# left out, a folder and any other file open in the editor above, and so does a kind whose editor is not installed. Settings,
# Projects has the fold "Editor for a kind of file".
# [editor_kinds]
# rust = "zed"
# markdown = "vscode"

# Your own agents, or a known one started differently. The command is typed
# into a new shell, so aliases and version managers apply.
#
# [[agents]]
# name = "Claude, no questions"
# command = "claude --dangerously-skip-permissions"
#
# An agent that speaks the Agent Client Protocol (Gemini CLI, and the adapters
# for Claude Code, Codex and others) is run by `cursio acp`, which is the screen
# it does not have: it is then a tab like the others, it is on the rail, and
# `cursio send` and `cursio wait` work on it. What it may do without asking is
# said with --approve: ask (the default), read (look at things, change
# nothing) or all.
#
# [[agents]]
# name = "Gemini (ACP)"
# command = "cursio acp --approve read -- gemini --experimental-acp"

# Computers that a Manager's NEW workers may be put on when its call says `cursio agent start --anywhere` (the tool `agent_start` with `anywhere`), under
# [orchestration]. None until you list one. Each is the `name` of a [[machine]] below, how many workers of Cursio's may be there at once, and the folders there
# that hold a clone of a project. A Computer is chosen only when it says it is on, has room, has the same project at the same commit, and has the agent with the
# account the Manager uses; Cursio copies nothing to it and gives it no right. A start that fits none waits, and goes by itself to the first that does; a worker
# that is running is never moved.
# [[orchestration.computer]]
# name = "devbox"
# workers = 2
# folders = ["/home/me/work/app"]

# Other computers, over ssh. Each shows as a chip in the bar; the programs
# run there, and keep running when the window closes or the network drops.
# They need Cursio on the other side (`cursio --stdio` is what ssh starts), on the
# usual paths or at the given one. Log in once from a terminal first, so that
# the host is trusted: Cursio never asks for a password.
#
# The panes there are started by that login, so a shell rc that hands every ssh
# login to something else (a tmux session, say) hands the panes to it as well.
# `command` may begin with `env`, to give what such an rc looks for: for
# instance "env DISABLE_AUTO_TMUX=1 ~/bin/cursio".
#
# [[machine]]
# name = "devbox"
# host = "me@devbox.example.com"
# command = "~/bin/cursio"
# ssh_args = ["-p", "2222"]
# watch = true     # its agents are on the rail even when it is not open: asked every 5 s while one works, else every 30 s
#
# A port of that computer made a port of this one (over its own ssh, which is ended with the computer's tab), so
# that http://localhost:3000 here is what listens on 3000 there. `local` is 1024 or more; `remote` is the same
# when it is left out; a forward that is turned off stays written down and is not made.
#
# [[forward]]
# machine = "devbox"
# local = 3000
# remote = 3000
# label = "web"

# Automations: an agent or a command that starts by itself, on a time or on an
# event. The session server keeps them, so they go on when the window is shut
# (and run only while it is running). `cursio schedule list` says when each is
# next, `cursio schedule history` what they did, `cursio schedule check "daily
# 09:00"` what a time says. The times: every 30m (also 2h, 1d), daily 09:00,
# weekdays 18:30, weekly mon 10:00, a cron line of five fields, on file_changed
# "src/**/*.rs" debounce 30s, on agent_done "NAME/SEAT", on agent_failed
# "NAME/SEAT" (a rescuer, once for each failure of that agent), on github
# pr_opened (also review_requested and checks_failed: it asks the gh you are
# signed in with, in the project, about once a minute). The time zone is this
# computer's unless tz says one (Europe/Moscow). What an automation starts is an
# agent or a command in a project. A run that is due while the one before it
# goes on is skipped, or with on_overlap set to queue, waits for it. A run is
# called timed out after max_minutes, and its panes, which stay open to be
# looked at, are ended at twice that. An automation with a mistake is told by
# `cursio doctor` and does not run; the others do. With only_if set to a program,
# that program is asked first, in the project, before a run that starts by
# itself, and the run goes on only if it prints something: nothing printed is a
# quiet run, so no agent is woken for it. After three runs that fail in a row an
# automation is switched off (its enabled key becomes false) and its card says
# so. about is a line of what it is for.
#
# [[schedule]]
# name = "nightly-review"
# when = "weekdays 02:00"
# agent = "claude"
# project = "~/Projects/app"
# prompt = "Review what changed yesterday."
# about = "Looks over yesterday's commits and says what looks wrong."
# only_if = "git log --since=yesterday --oneline"
# on_overlap = "skip"
# max_minutes = 90
# enabled = true

# Agents of your own that speak the Agent Client Protocol. The list of agents (Settings,
# Agents) shows them, checks one when you press Check, and starts a thread
# with it. `command` is the program alone (a name or a path) and `args` are its words,
# as a list: no shell line. `env` are the names of the variables it reads, never their
# values. A name at the top of this file in default_chat_agent is the agent that New
# Thread starts (the catalogue's Set as default writes it).
#
# [[acp_agent]]
# name = "My Agent"
# command = "my-agent"
# args = ["--acp"]
# env = ["MY_AGENT_API_KEY"]
# cwd = "~/work"

# Profiles: a name for one way of starting an agent (Settings, Agents). Each has a name, an agent (one of the agents Cursio
# knows: claude, codex, omp, pi, cursor, opencode, gemini, grok, dsh), and what it starts with: a model, an effort and a mode, as
# that agent words them, and one line that says when to use it. The `+` menu of the tab strip lists them, and a Manager reads them
# through `cursio agent list` and starts a worker by one (`cursio agent start --profile Review`). A worker never starts with more
# power than its Manager, and that includes the power of the profile's mode. Leave a key out for the agent's own.
# A name at the top of this file in default_profile is the profile that New Thread starts (Settings, Agents, "New Thread
# starts with"): its agent, with its model, effort and mode. Left out, a new Thread is the agent that was used last.
#
# [[profile]]
# name = "Review"
# agent = "claude"
# model = "opus"
# effort = "high"
# mode = "plan"
# when_to_use = "A second look at a change before it is merged"

# Workers: how far an agent in a pane may go when it starts other panes or agents
# (`cursio agent start`, `cursio spawn`). A `max_depth` of 1 lets a Manager start
# workers, and refuses workers of workers; a `max_children` of 6 limits how many
# workers one Manager may have at work at once (an agent that is starting, working
# or waiting for you counts; one that is done or has failed does not). The panes it
# keeps open, finished ones too, are held to four times that many, and to 64 at most.
# `helpers_open` says where a worker opens: "tab" is a tab of its own, listed under its
# Manager's row; "beside" puts the first two beside the Manager in its tab. `helpers_close` closes
# the tab of a worker that has finished, once you have looked at it and it has stood that long:
# "never" leaves it, "5m", "30m" or "1h" closes it. A pinned tab stays.
# [orchestration]
# enabled = true
# max_depth = 1
# max_children = 6
# helpers_open = "tab"
# helpers_close = "never"

# Whether Cursio's start-of-session hook tells an agent in a Cursio pane where it
# is and what it can do. Off until an agent's Set up switch (Settings, Agents) is turned on,
# or the first run's "Teach my agents about Cursio" is answered Yes.
# tell_agents = false

# What the "Ask the agent" menu of the Changes view, and the palette's "Ask the Agent to
# ...", put on the agent's line (you read it, add to it and send it). Each is a sentence;
# {branch}, {base}, {folder} (where the agent works) and {pull} (the number and address of
# the pull request) are filled from the project as it is, and an ask whose sentence has one
# that the project has not (a pull request that is not there yet) is not offered. Keys:
# git_commit, git_commit_push, git_pull_request (for opening and for updating), git_review,
# git_fix_comments, git_conflicts. What is left out is Cursio's own sentence.
# [prompts]
# git_commit = "Commit what I changed on {branch}, in small commits with clear messages."
# git_review = "Review {branch} against {base}: what is wrong, what is risky, what is missing."

# The models that you starred in a Thread's list of models, for each agent by its key (claude, codex,
# omp, pi, cursor, opencode, gemini, grok, dsh). A starred model stands first in its group of the list.
# The star on a row writes it; a model that the agent no longer lists marks nothing.
# [model_stars]
# claude = ["sonnet", "haiku"]

# The models that an agent's list of models leaves out, for each agent by its key, as the values that
# the agent gives them. The model in use stays in the list. What is left out is the list as it was.
# (The settings, Agents, the page of an agent, under Model.)
# [model_hidden]
# claude = ["haiku"]

# The program, with its flags, that starts a built-in agent that is not on the PATH, by its key. One line,
# as you would type it, with nothing of a shell in it. It is the whole line that starts the agent, in
# place of the one that Cursio has for it, so it has the flags that the agent needs to speak to Cursio
# (the settings, Agents, the page of the agent, Show the command, say the line that it replaces).
# What is left out is how it was. (The settings, Agents, the page of an agent, at its foot.)
# [agent_program]
# gemini = "/opt/tools/gemini --experimental-acp"

# The model that writes the small jobs of an agent, by its key: the words of a commit and of a pull
# request that "Write it for me" asks for. What is left out is how it was: the model that the Thread
# started with. (The settings, Agents, choose it, among the models that you starred.)
# [small_job_model]
# claude = "haiku"

# Which way an agent is reached by, for an agent that has two, by its key: `acp`, the way every agent is
# reached, or `sdk`, the agent's own wire that Cursio turns into the same conversation (dsh has both; the
# others are left as they are). What is left out is `acp`.
# [agent_route]
# dsh = "acp"

# Which agents the + menu lists, and in what order, each by its id as the list of agents spells it
# (claude-code, codex, gemini-cli ...). `order` puts the agents it names first, in that order (the agent
# in use and the default still lead); `hidden` leaves an agent out of the menu, unless a Thread is with it.
# What is left out is the menu as it was. (The settings, Agents, the page of an agent.)
# [agent_menu]
# order = ["codex", "claude-code"]
# hidden = ["gemini-cli"]

# Plugins: extensions in ~/.config/cursio/plugins/<id>/plugin.toml. Each plugin
# runs in its own supervised process and stays off until you enable and approve
# it (`cursio plugin list`, `cursio plugin enable <id>`, or Settings -> Plugins).
# Per-plugin tables under `plugin.<id>` pass settings and the names of any
# environment variables (`env`) that plugin is allowed to read. A plugin that comes
# with Cursio needs no enabling: it is on until you turn it off, which writes its id
# under `disabled`.
# [plugins]
# enabled = []
# catalogs = []
# disabled = []
# [plugin.example]
# watch = false

# A few settings can differ for one project (Settings, "This project", writes them here). The
# folder is the project's, from the root or from ~. Only these settings may differ: default_chat_agent,
# the level of the tools of a Thread (chat_tools), the keeping of files at each turn (checkpoints),
# the notifications' enabled, bell, programs, finished_after and agent_idle, what stands behind its Threads
# (thread_background; the card of Scene… in the palette writes it), and the days after which
# a Task's Worktree is cleaned away (worktree_clean_days after a merge, worktree_idle_days unused; 0 is
# off, and says so for this project when the general setting is on). What a table
# leaves out is the general setting. A project may turn the tools of its Threads down, never
# above the general level. A file inside the project's folder is never read.
# [projects."/Users/you/code/scratch"]
# default_chat_agent = "Gemini CLI"
# worktree_idle_days = 14
# A project may also be called what you like (name), and have a mark before its name wherever it
# is drawn (logo). Settings, Projects, "Your projects" writes them. What a table leaves out is the
# folder's name and no logo. A project with removed set to true is taken out of Cursio's lists
# and nothing else: its folder and its Worktrees stay on the disk, and Put back, in the same place
# in Settings, takes the key out again.
# name = "Scratch pad"
# logo = "S"
# removed = false
# [projects."/Users/you/code/scratch".notifications]
# bell = false
"##;

/// The template that a new config file is made from on this system: `TEMPLATE` itself, the very same bytes, on a Mac and on Linux, and on Windows the same
/// template said in the words that Windows has (`windows_template.rs`). A test reads `TEMPLATE`, whatever the system.
pub fn template() -> std::borrow::Cow<'static, str> {
    windows_template::template_for(windows_template::here())
}

/// `template` for a system that a test names: the file of a Windows, asked for on a Mac.
#[cfg(any(test, test_support))]
pub fn template_for(windows: bool) -> std::borrow::Cow<'static, str> {
    windows_template::template_for(windows)
}

/// Makes sure a config file exists to be edited, and says where it is.
pub fn ensure_config_file() -> std::io::Result<PathBuf> {
    let path = config_path();
    ensure_config_file_at(&path)?;
    Ok(path)
}

/// Makes the file at `path` from the template when it is not there, and says whether this call made it. The file is made only if it
/// is not there (`atomic_file::write_new`): two Cursios that start in the same moment both find it missing, and a check that comes first and a
/// write that comes after would let the second write over what the first made and the person had begun to edit. It is there whole or not
/// at all: a file that was made by its name and then written is, when the process is killed or the disk fills in between, an empty file
/// that the next start finds and leaves as it is, with no template in it for the person to edit. It takes the path so that a test can
/// reach it without the person's own config.
fn ensure_config_file_at(path: &std::path::Path) -> std::io::Result<bool> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::atomic_file::write_new(path, template().as_bytes(), crate::atomic_file::Mode::Usual)
}

/// Opens the config file in the user's text editor.
pub fn open_settings() -> std::io::Result<()> {
    open_text(&ensure_config_file()?)
}

/// Opens the file at `path` as text, in the editor of the machine.
pub fn open_text(path: &std::path::Path) -> std::io::Result<()> {
    let opener = if cfg!(target_os = "macos") {
        std::path::PathBuf::from("/usr/bin/open")
    } else if cfg!(windows) {
        // Windows has no `xdg-open`: the file is shown as text in the editor that every Windows has.
        crate::os_exec::text_editor()
    } else {
        crate::agents::on_path("xdg-open")
    };
    open_with(&opener, path)
}

/// Runs `opener` with the file as its one argument: the name goes to the program as it is, and never into a line that a shell would cut at a space or an ampersand.
fn open_with(opener: &std::path::Path, path: &std::path::Path) -> std::io::Result<()> {
    let mut command = std::process::Command::new(opener);
    if cfg!(target_os = "macos") {
        // The editor that text files open in, not whatever claims `.toml`.
        command.arg("-t");
    }
    command.arg(path).spawn().map(crate::os_process::leave_to_itself)
}

// ---- state ---------------------------------------------------------------

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AxisState {
    Columns,
    Rows,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum NodeState {
    Leaf {
        pane: u32,
        cwd: Option<String>,
    },
    Split {
        axis: AxisState,
        ratio: f32,
        first: Box<NodeState>,
        second: Box<NodeState>,
    },
}

/// The most splits one inside another that a layout is written with. The file is JSON, serde_json reads brackets 128 deep, a split takes
/// two of them, and the file, the tab and its root take a few: 61 splits were read back and 62 were not, and then every tab of the layout
/// was set aside with it and the next start began clean (b462, `restore_deep_tests`).
const MOST_SPLITS_DEEP: usize = 56;

impl AxisState {
    fn across(self) -> AxisState {
        match self {
            AxisState::Columns => AxisState::Rows,
            AxisState::Rows => AxisState::Columns,
        }
    }
}

impl NodeState {
    /// How many splits lie one inside another along the longest way down.
    fn splits_deep(&self) -> usize {
        match self {
            NodeState::Leaf { .. } => 0,
            NodeState::Split { first, second, .. } => 1 + first.splits_deep().max(second.splits_deep()),
        }
    }

    /// The panes of the tree from the first to the last, each with the folder it was in.
    fn panes_in_order(&self, into: &mut Vec<(u32, Option<String>)>) {
        match self {
            NodeState::Leaf { pane, cwd } => into.push((*pane, cwd.clone())),
            NodeState::Split { first, second, .. } => {
                first.panes_in_order(into);
                second.panes_in_order(into);
            }
        }
    }

    /// The tree as it is written: as it stands while it is no deeper than a file can hold, else the same panes in the same order as halves
    /// of halves with the two ways taking turns, which is as shallow as a tree of them can be. Every pane stays, and the shares go back to
    /// even: that is worth less than the tabs of the person, which were all lost when the file could not be read.
    fn readable(&self) -> NodeState {
        if self.splits_deep() <= MOST_SPLITS_DEEP {
            return self.clone();
        }
        fn halves(panes: &[(u32, Option<String>)], axis: AxisState) -> NodeState {
            match panes {
                [(pane, cwd)] => NodeState::Leaf { pane: *pane, cwd: cwd.clone() },
                _ => {
                    let (first, second) = panes.split_at(panes.len() / 2);
                    NodeState::Split { axis, ratio: 0.5, first: Box::new(halves(first, axis.across())), second: Box::new(halves(second, axis.across())) }
                }
            }
        }
        let mut panes = Vec::new();
        self.panes_in_order(&mut panes);
        halves(&panes, AxisState::Columns)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TabState {
    pub root: NodeState,
    pub focused: u32,
    /// The name the user gave the tab; without one it shows what runs in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The folder of the project the user kept the tab with: it stays among that project's tabs, whatever
    /// its shell does. Written as `pinned`, which is what it was called before a tab could be pinned to the
    /// start of the row.
    #[serde(default, rename = "pinned", skip_serializing_if = "Option::is_none")]
    pub kept_with: Option<String>,
    /// Whether the user pinned the tab to the start of the row, as a browser does. Written as `pin`; a layout
    /// from before this has none, and its tabs are not pinned.
    #[serde(default, rename = "pin", skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    /// What the user marked the panes with (a colour, a picture), by the number
    /// of the pane: `coral:rocket`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub marks: std::collections::BTreeMap<u32, String>,
    /// The pane that filled the tab when it was saved (zoomed), by its number: the others were running behind it. Written
    /// as `zoom`; a layout from before panes could be zoomed has none.
    #[serde(default, rename = "zoom", skip_serializing_if = "Option::is_none")]
    pub zoomed: Option<u32>,
    /// The panes whose agent the user marked as a manager (`wire::Request::Manager`), by the number of the pane, so that the mark goes with
    /// the pane when a new server has to make it again. Written as `managers`; a layout from before has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub managers: Vec<u32>,
    /// The agents that were running in the tab's panes (`PaneId.0` -> `SavedAgent`), so that a new session server can
    /// carry each on where it was.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub agents: std::collections::BTreeMap<u32, SavedAgent>,
    /// The panes that float over the tab (`workspace/float`): panes of the tab that are in no tree, each in a corner. Written as `floats`;
    /// a layout from before panes could float has none, and none of its panes floats.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub floats: Vec<FloatState>,
    /// What the panel at the right of the panes keeps for this tab (`PanelState`). Written as `panel`; a layout from before has none, and
    /// the tab takes the width and the page that the panel had last. A `panel` that this build cannot read costs the memory and not the tab.
    #[serde(default, deserialize_with = "or_none", skip_serializing_if = "Option::is_none")]
    pub panel: Option<PanelState>,
}

impl TabState {
    /// The numbers of the panes of the tab: the panes of the tree from the first to the last, and then the floating ones.
    pub fn panes(&self) -> Vec<u32> {
        let mut panes = Vec::new();
        self.root.panes_in_order(&mut panes);
        panes.into_iter().map(|(pane, _)| pane).chain(self.floats.iter().map(|float| float.pane)).collect()
    }

    /// The folders that the panes of the tab were in: the panes of the tree from the first to the last, and then the floating ones.
    pub fn folders(&self) -> Vec<String> {
        let mut panes = Vec::new();
        self.root.panes_in_order(&mut panes);
        panes.into_iter().filter_map(|(_, cwd)| cwd).chain(self.floats.iter().filter_map(|float| float.cwd.clone())).collect()
    }
}

/// What the panel at the right of the panes (the files and the changes) keeps for one tab (`workspace::panel_memory`): how wide it was
/// made, and which page it showed. Each part is read alone: a width that is not a number costs the width and not the page.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct PanelState {
    /// How wide it was made, in points, once its edge was taken, in a layout from before the panel took a share of the room: read as the width it begins with, and
    /// written only while the tab has no `ratio` (`workspace::files_panel::Made`).
    #[serde(default, deserialize_with = "or_none", skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    /// What share of the room beside the list the panel was made, once its edge was taken; none is half.
    #[serde(default, deserialize_with = "or_none", skip_serializing_if = "Option::is_none")]
    pub ratio: Option<f32>,
    /// The page: `changes`, `branch` (the Changes of the branch against its base) or `staged`, or a plugin's tab (`plugin:ID:PANEL`); none
    /// is the files, and so is a word that this build does not know.
    #[serde(default, deserialize_with = "or_none", skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
}

/// A pane that floats over its tab, as it is saved: which pane, the folder it was in (so that a fresh session server starts it there), the
/// corner it stands in, the share of the tab it was resized to, the pane it floats over and the place it popped out of.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FloatState {
    pub pane: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// `top-left`, `top-right`, `bottom-left` or `bottom-right`; a word that is none of them reads as `bottom-right`.
    #[serde(default)]
    pub corner: String,
    /// The share of the tab's width and height it takes, once it was resized by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<(f32, f32)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<FloatHome>,
    /// Put away into the strip along the foot of the tab: written only when it is, so a layout with none minimized is what it was.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub minimized: bool,
}

/// Where a float popped out of: the pane it stood beside, on which side (`left`, `right`, `up`, `down`), and the corner it was given.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FloatHome {
    pub beside: u32,
    pub side: String,
    pub corner: String,
}

/// What an agent pane had in it when the layout was saved, so that a new session server after a restart or a crash can
/// carry the agent on in the same pane (`workspace/carry_on`).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SavedAgent {
    /// The known product when the agent is one of Cursio's six (`Claude`, `Codex`, `Omp`, `Pi`, `Cursor`, `OpenCode`). A word of an
    /// agent that only a newer build knows reads as none, and the pane is carried on by `agent` (its key, which says the same).
    #[serde(default, deserialize_with = "or_none", skip_serializing_if = "Option::is_none")]
    pub product: Option<crate::sessions::Product>,
    /// The product's key (`claude`) or the chat agent's name (`Fake ACP`).
    pub agent: String,
    /// The command that starts a chat pane (`cursio acp ...`), when it is a chat or a custom ACP agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// The session identifier, kept only when the program told it (through `cursio hooks`, the chat's `Hello`, or
    /// `--resume` when the pane was started to resume a known session): never a guess from which file in the folder is newest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Whether the pane is a chat (`true`) or an agent in its own terminal screen (`false`).
    #[serde(default)]
    pub chat: bool,
    /// When the agent was last seen in the pane, in seconds since the Unix epoch.
    #[serde(default)]
    pub seen_at: u64,
    /// The note that a Thread which went on with another agent in its own pane begins with (`Continued with Codex · Summary`). The new agent's
    /// session holds only the pointer to the brief, so a window that is opened again is told the pointer alone: the note goes with the saved
    /// Thread and is put above the pointer again, which keeps the pointer a small card (`ChatLog::seam`). None for a Thread that was never
    /// switched, and for what a build before this one saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seam: Option<String>,
    /// When the program of an agent's own screen began, in seconds since the Unix epoch (`Terminal::program_began`). A window that opens the layout again attaches to the program, or starts
    /// it again at its session, and would take the moment it found it for its start: what the person picked on the screen before the close is older than that, and the Thread that the
    /// screen goes to would never read it (`vendors::session_picks`). None for a Thread, and for what a build before this one saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub began_at: Option<u64>,
    /// What a screen holds for the Thread it came from (`Terminal::carries_picks`): the options that the Thread had picked, so that a window that is closed in between still asks the
    /// Thread that comes back for them. A Thread holds the same while its agent is not up and the window still waits for it (a Thread that came back from a screen has not been asked yet),
    /// so that a window that is closed in the middle of that asks again. Empty for a Thread that is up, for a screen that holds none, and for what a build before this one saved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picks: Vec<SavedPick>,
    /// The name that the pane wore through a switch of its form (`Terminal::wears`): what its head and its tab said, which the session goes on wearing in either form until its program
    /// or its agent says a name of its own. A window that is opened again puts it back, or the screen that comes up would be called by what its program says of every session and the
    /// name would change at the next press. None for a pane that wears no name, and for what a build before this one saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worn: Option<String>,
    /// Whether the pane is the new tab's page that nobody has answered (`workspace/start_tab`): the Thread that stands behind it was started to be chosen from. A window that is
    /// opened again shows the page over that Thread again, and never a shell in its place. False for any other pane, and for what a build before this one saved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub page: bool,
    /// Whether the page that nobody answered is the cold one (`Pane::cold_page`): the agent that a new tab takes opens in its own screen, so no Thread of it was started under the page and the
    /// tile that is lit is that agent's. A page that has no Thread under it and is not cold is the page of a split of a Terminal, which lights the Terminal (`SavedAgent::is_bare_page`).
    /// False for any other pane, and for what a build before this one saved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cold: bool,
    /// Whether the Thread was in the middle of a turn when the layout was saved (`ChatLog::working`, or the offer to go on that stood for it): a restart cuts such a turn, and the
    /// window that carries the Thread on says so and offers `Continue where it stopped` (`chat_ui::continue_where`). False for a Thread that was at rest, for a screen, and for
    /// what a build before this one saved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_turn: bool,
    /// Whether anything was said in the Thread: a message was sent, or the Thread went back to a session that had some. A Thread that was never spoken to holds the id of a session that
    /// its agent has not filed yet (most agents write a session's file at the first message), so a restart that finds no file is no loss: the Thread begins anew, with no note that a
    /// session is gone. It is written only when it is false, and a layout without it is read as spoken, so that nothing a build before this one saved is read differently
    /// (`Default` says true, and this field has no default of its own, so that the container's is the one that fills it).
    #[serde(skip_serializing_if = "is_true")]
    pub spoken: bool,
}

impl Default for SavedAgent {
    fn default() -> Self {
        SavedAgent {
            product: None,
            agent: String::new(),
            command: None,
            session: None,
            chat: false,
            seen_at: 0,
            seam: None,
            began_at: None,
            picks: Vec::new(),
            worn: None,
            page: false,
            cold: false,
            in_turn: false,
            spoken: true,
        }
    }
}

impl SavedAgent {
    /// Whether the record is of a page that has no Thread under it (the cold page of a new tab, the page of a split of a Terminal): a page over a plain shell, with no line that began an agent.
    /// A window that is opened again makes it anew over the shell, and never starts an agent for it (`workspace/start_tab`).
    pub fn is_bare_page(&self) -> bool {
        self.page && self.chat && self.command.is_none()
    }

    /// Whether the record is of a Thread that had no agent in it (`ChatLog::agentless`: the Thread of a new tab where no agent was found, or one that was imported from a file before an
    /// agent was chosen): no program, no line that began one, no session, and no name, or the word `Agent` that a build before this one wrote in its place (in the language of its window).
    /// Such a Thread is brought back as the Thread with no agent that it was (`bring_back_agentless_thread`), and never judged as an agent called `Agent` that is not installed.
    pub fn is_agentless_thread(&self) -> bool {
        let name = self.agent.trim();
        self.chat
            && !self.page
            && self.product.is_none()
            && self.command.is_none()
            && self.session.is_none()
            && (name.is_empty() || name == "Agent" || name == tr!("Agent"))
    }
}

fn is_true(value: &bool) -> bool {
    *value
}

/// One option that a screen holds for its Thread (`SavedAgent::picks`): the option, the value it stands at, and the first of its choices (the agent's own first mode is the one it
/// begins in, and no flag is given for it).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SavedPick {
    pub id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub category: String,
    pub current: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub first: String,
}

/// A tab that was closed, kept so that "Reopen Closed Tab" can bring one like it back: where it was, what it was
/// called and marked with, and the session of the agent in it, if that can be gone back to. The program that ran in it
/// is kept alive by the session server for `closed_tab_keep_secs` (`kept`), and brought back as it is; after that, or with the keeping off,
/// closing a tab has ended it and Reopen starts a new one.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ClosedTab {
    /// What the tab said of itself when it was closed, for the list of closed tabs.
    pub title: String,
    /// The name the user gave the tab, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What the pane in front was marked with (a colour, a picture): `coral:rocket`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
    /// Whether it was pinned to the start of the row (`pin`, as in a tab's own record: `pinned` there is the project).
    #[serde(rename = "pin", skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    /// The folder of the project it was kept with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept_with: Option<String>,
    /// The folder of the pane in front.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// The agent that ran in it (`sessions::Product::key`) and the session it was in, when it can be gone back to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Whether that was as a conversation (a chat) and not in the agent's own screen.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub chat: bool,
    /// The command that started the conversation in this tab, so reopening it uses the same adapter/stand-in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_command: Option<String>,
    /// The note that a Thread which went on with another agent in its own pane begins with (`SavedAgent::seam` says why it is kept): the session
    /// that a reopened tab goes back to holds only the pointer to the brief, so the note goes with the closed tab and is put above the pointer
    /// again. None for a Thread that was never switched, and for what a build before this one kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seam: Option<String>,
    /// The name that the pane wore through a switch of its form (`Terminal::worn`, which `SavedAgent::worn` keeps for a window that is opened again): a screen that wore the title of its
    /// Thread is made again as a new pane, where the program names itself or says no title at all, so without it the tab that came back said the program's word and not what it said when it was
    /// closed. None for a pane that wore none, and for what a build before this one kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worn: Option<String>,
    /// Whether nobody spoke in the Thread when it was closed (`workspace::carry_on::thread_spoken` said no): the session id it holds belongs to a session that most agents have not
    /// filed yet (they write it with the first message), so the tab that comes back begins a new Thread of the agent and never asks it to go back to that id, which they answer with
    /// `Resource not found`. The inverse of `SavedAgent::spoken`, so that the derived `Default` and a record that a build before this one kept both read as a Thread that was spoken to.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silent: bool,
    /// The section of the list of tabs at the side that the tab stood in (`list_memory`), by its name: the list lets go of a tab that is closed, so the record keeps it and the tab
    /// that comes back is put in the section again, where the section is still there (a section that was renamed meanwhile is followed, one that was taken away puts the tab in none).
    /// None for a tab that stood in none, and for what a build before this one kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// The programs of the tab, while the session server still keeps them alive for it (`closed_tab_keep_secs`): Reopen takes them back and no new program is started. None for a tab that was
    /// closed with the keeping off, for a Browser, and once the server has ended the programs; and for what a build before this one kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<KeptTab>,
    /// The place the tab had in the row of the window's tabs when it was closed (from 0), so that the tab that comes back stands there again, as a browser's does, and not at the end of the row:
    /// where the row is shorter by then it stands last, and a pinned tab stays among the pinned (`Workspace::move_tab`). None for what a build before this one kept, which comes back at the end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<usize>,
}

/// What a closed tab needs to be brought back with the programs it had (`ClosedTab::kept`): how the tab stood, until when the server keeps its panes, and what each pane was to the window.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct KeptTab {
    /// The tab as it stood when it was closed: the tree of its panes, the zoom, the floats, the marks, the panel: what a window that is opened again lays out.
    pub tab: TabState,
    /// When the server lets the panes go, in seconds since the Unix epoch by the clock of this computer: the line of the list says how long is left by it.
    #[serde(default)]
    pub until: u64,
    /// The panes as the window held them (number, shell, size, folder), for the window to hold them again: only what a pane is, and none of what was said in it.
    #[serde(default)]
    pub panes: Vec<crate::wire::PaneInfo>,
    /// The names that a person gave the panes (`pane_names`), by the number of the pane, for the panes that come back.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub names: std::collections::BTreeMap<u32, String>,
    /// Which server holds the panes (`Session::server_id`): the numbers of the panes mean nothing to another one, so a record that stands where the server is another is no record of programs.
    #[serde(default)]
    pub server: u64,
    /// The words that were typed into the Thread of a pane and not sent, by the number of the pane, for a Thread that had no session to keep them under (the draft of one that has is found by
    /// its session): the pane's number is let go of when it is closed, and the pane that comes back keeps it, so reopening puts the words back under it.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub words: std::collections::BTreeMap<u32, crate::scrollsave::ChatDraft>,
}

/// One file of the Changes list that a person marked as viewed (`workspace::card::viewed` keeps and reads them): the folder of the
/// project, the file's path in it, and a fingerprint of the file's change as it was when it was read, as 16 hex digits. The file is
/// viewed for as long as its change is that one, so a tick of a file that has changed since is not there to be seen, and one that
/// the file comes back to is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewedTick {
    pub folder: String,
    pub path: String,
    pub print: String,
}

/// The most ticks that a layout holds, of all folders together; past it the oldest go first.
pub const VIEWED_MOST: usize = 2_000;

/// The longest folder or path of a tick, in bytes. A longer one is not a tick: no one ticked a file whose path is that long, and a
/// layout that holds two thousand of them would be megabytes.
pub const VIEWED_MOST_NAME: usize = 1_024;

/// The most bytes of the layout that the ticks take together. A layout past `STATE_MOST_BYTES` is moved aside whole at the next start,
/// with the person's tabs in it, so what a very deep tree of very long names could add to it has a limit of its own and not only a
/// count: two thousand ticks of ordinary names are a third of this.
pub const VIEWED_MOST_BYTES: usize = 1 << 20;

/// Whether a folder or a path can be a tick's: it says something, it is not more than `VIEWED_MOST_NAME` bytes, and no character of it
/// is a control (a name with a line break in it is a name git writes in quotes and is not ticked; and a control character takes six
/// bytes of the file for one of the name).
pub fn viewed_name_fits(text: &str) -> bool {
    !text.is_empty() && text.len() <= VIEWED_MOST_NAME && !text.chars().any(char::is_control)
}

/// What a tick takes of the layout: its two names (a quote or a backslash in them is written as two bytes) and what the file adds
/// round each one (the keys, the print, the indent of the lines that it is written in).
pub fn viewed_weight(folder: &str, path: &str) -> usize {
    const WRITTEN_ROUND: usize = 96;
    let written = |text: &str| text.len() + text.bytes().filter(|byte| matches!(byte, b'"' | b'\\')).count();
    WRITTEN_ROUND + written(folder) + written(path)
}

/// Where the window was, in points on the screen: counted from the corner of the desktop on Windows (less what a task bar at the top or at the left takes of the display, `placement_screens`), and from the corner of the screen
/// that the window is on on a Mac, as each system counts the place of a window that it is asked to open at.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct WindowState {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// Whether the window was maximized, which only a Windows window says (a Mac keeps no word of it). The place above is then the one it
    /// comes back to when it is made normal again, as the system holds it. Written only when it is true, so a file from before reads as a
    /// window that is not maximized and a window that is not maximized writes the file it always did.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub maximized: bool,
}

/// A screen: where it starts and how big it is.
pub type Screen = (f32, f32, f32, f32);

/// The screens that `WindowState::placed` is given for the displays there are, from the whole of each display and what is left of it for windows (what the menu bar, the Dock or the task bar leaves), both in
/// points. A Mac counts the place of a window against what is left, so that is its screen. A Windows window is kept and opened by its placement, which the system counts from the corner of what is left and not
/// from the corner of the desktop: a task bar at the top or at the left moves what is left down or to the right, and the zero of every place with it, so a window that sits against the top left of what is left is
/// at the corner of its display in the place that is kept. The screen there starts where its display does and is as wide and as high as what is left. A task bar at the foot or at the right moves nothing, and
/// the two are then the same.
pub fn placement_screens(displays: &[(Screen, Screen)], windows: bool) -> Vec<Screen> {
    displays.iter().map(|&(whole, work)| if windows { (whole.0, whole.1, work.2, work.3) } else { work }).collect()
}

/// How far the zero of a place is from the corner of the display, right and down, from the whole of the display and what is left of it for windows (both in points, as `placement_screens` has them). A Windows place is counted
/// from the corner of what is left, so a task bar at the top or at the left moves the zero of every place down or to the right by the bar's thickness: a window that stands at `bounds` as the desktop counts it (`Window::bounds`,
/// `PlatformDisplay::visible_bounds`) is asked for at `bounds` less this. A task bar at the foot or at the right moves nothing, and nor does any display of a Mac.
pub fn placement_shift(whole: Screen, work: Screen, windows: bool) -> (f32, f32) {
    if windows { (work.0 - whole.0, work.1 - whole.1) } else { (0.0, 0.0) }
}

impl WindowState {
    /// The window as it comes back, against the work area of each screen there is now (what the menu bar, the Dock or the task bar leaves) and the index of
    /// the main one (`main`): the screen is the one that shows most of the window, if it shows enough of it to take it by the bar (`GRAB`), and where two
    /// show it alike the main one, so that the order of the list never decides; the window is then whole inside that screen. (A Mac counts the place of a
    /// window from the corner of the screen it is on, so its screens lie over each other and only how much of the window each shows tells them apart.) A screen that went
    /// with an unplugged monitor leaves no such place, and the window is put
    /// whole in the middle of the main screen instead, so that it is never where it cannot be seen. The size is kept within the screen and
    /// above the smallest the window works at. `maximized` is kept as it was, and the place is fitted all the same: it is where the window
    /// goes back to when it is made normal. The index of the screen it is put on is given back. None for what is no place, no screen at all,
    /// or no main screen.
    pub fn placed(self, screens: &[Screen], main: usize, smallest: (f32, f32)) -> Option<(WindowState, usize)> {
        const GRAB: (f32, f32) = (120.0, 60.0);
        let finite = |(x, y, width, height): Screen| [x, y, width, height].iter().all(|value| value.is_finite());
        if ![self.x, self.y, self.width, self.height].iter().all(|value| value.is_finite()) {
            return None;
        }
        let main_screen = *screens.get(main)?;
        if !finite(main_screen) {
            return None;
        }
        // How much of the window a screen shows, wide and high.
        let shown = |(sx, sy, sw, sh): Screen| {
            (
                ((self.x + self.width).min(sx + sw) - self.x.max(sx)).max(0.0),
                ((self.y + self.height).min(sy + sh) - self.y.max(sy)).max(0.0),
            )
        };
        let own = screens
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, screen)| finite(*screen))
            .filter(|(_, screen)| {
                let (wide, high) = shown(*screen);
                wide >= GRAB.0 && high >= GRAB.1
            })
            .max_by(|(one_at, one), (other_at, other)| {
                let (shown_one, shown_other) = (shown(*one), shown(*other));
                // Screens that show the window alike are not told apart by where the system lists them (monitors of different scales lie over each other in points): the main one has it, else the one nearer the top left.
                (shown_one.0 * shown_one.1)
                    .total_cmp(&(shown_other.0 * shown_other.1))
                    .then_with(|| (*one_at == main).cmp(&(*other_at == main)))
                    .then_with(|| other.1.total_cmp(&one.1))
                    .then_with(|| other.0.total_cmp(&one.0))
            });
        let (index, (sx, sy, sw, sh), at_home) = match own {
            Some((index, screen)) => (index, screen, true),
            None => (main, main_screen, false),
        };
        let width = self.width.clamp(smallest.0, sw.max(smallest.0));
        let height = self.height.clamp(smallest.1, sh.max(smallest.1));
        let (room_x, room_y) = ((sw - width).max(0.0), (sh - height).max(0.0));
        let (x, y) = if at_home {
            (self.x.clamp(sx, sx + room_x), self.y.clamp(sy, sy + room_y))
        } else {
            (sx + room_x / 2.0, sy + room_y / 2.0)
        };
        Some((WindowState { x, y, width, height, maximized: self.maximized }, index))
    }
}

/// The layout file format version that this build writes and understands.
pub const STATE_VERSION: u32 = 1;
/// How many starts in a row that began restoring a layout and did not get as far as a save make it a loop (`State::restoring`): the layout is set aside at the start that finds this many
/// marks in it. A start that was cut short once (a kill, a power cut) is not one: the layout is restored again.
pub const RESTORES_IN_A_ROW: u32 = 2;
/// The largest layout file `State::load_from` will read: anything past this is moved aside as unreadable. It is the largest that is written too (`write_state_file`), so that
/// what the next start would set aside is never what was saved.
pub const STATE_MOST_BYTES: u64 = 4 << 20;

fn is_current_state_version(version: &u32) -> bool {
    *version == 0 || *version == STATE_VERSION
}

fn is_zero_u32(value: &u32) -> bool {
    *value == 0
}

/// A folder as the layout is written. `serde` writes no path that is not UTF-8 (half of a letter in a Windows name, a byte that no letter begins
/// with in a Unix one), and a layout that has one folder like that cannot be made into text at all: no tab of the session is in the file. The folder
/// of a pane is written in its lossy form (`workspace::settings`), and so is this one.
pub fn folder_as_text<S: serde::Serializer>(folder: &std::path::Path, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&folder.to_string_lossy())
}

/// `folder_as_text` for a list of folders.
fn folders_as_text<S: serde::Serializer>(folders: &[std::path::PathBuf], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(folders.iter().map(|folder| folder.to_string_lossy()))
}

/// `folder_as_text` for a folder that may not be said.
fn some_folder_as_text<S: serde::Serializer>(folder: &Option<std::path::PathBuf>, serializer: S) -> Result<S::Ok, S::Error> {
    match folder {
        Some(folder) => folder_as_text(folder, serializer),
        None => serializer.serialize_none(),
    }
}

/// What the person made of the card of `Ask on the side` by hand (`chat_ui::side::layout`): how far it was carried from the place it comes at
/// (the right of its pane, under the top margin), and the width and the height that were taken by its edges. The card is at the right edge
/// when it comes, so it can only be carried to the left (`dx` is 0 or less) and down (`dy` is 0 or more), in design points. A width or a height
/// that was never taken is left out and the card has its own (its share of the pane, as high as its rows). What the pane has no room for is
/// held back where the card is drawn and is NOT written over here, so that a window made big again gives the card back where it was put.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SideCardState {
    pub dx: f32,
    pub dy: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f32>,
}

/// What the list of tabs at the side remembers of one tab for its sorts and its sections: the numbers of its panes, which is how a layout names a tab (as `muted` does), the section of the
/// person's own that the tab is in, and when the tab was first seen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListTab {
    pub panes: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opened: Option<u64>,
}

/// How the list of sessions was put in groups: the way it is grouped by, whether the groups stand in the order the person gave them, that order for each way, and
/// the groups that were folded to their head; and what its rows say besides the title (the switches `Show` of its funnel). What a group is made of is
/// `workspace::card::session_groups`; here are only the words that are kept. A list that is as it begins keeps nothing.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SessionGroups {
    /// "project", "folder", "updated", "status", "environment" or "agent"; empty is no groups. A word that this build does not know is no groups.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub by: String,
    /// The groups stand in the order the person gave them and not by what was written to last.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub by_hand: bool,
    /// The order the person gave, for each way (by its word): the ids of the groups, the first at the top.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub order: std::collections::BTreeMap<String, Vec<String>>,
    /// The ids of the groups that are folded to their head. Its word is not `folded`: the layout has a list of that name for the tabs of the strip.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub collapsed: Vec<String>,
    /// What the rows say: the keys of the pieces that are switched on under `Show` ("folder", "branch", "updated", "source", "pr"). None is the start, the time and the state
    /// of the pull request; a key that this build does not know is let go of.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show: Option<Vec<String>>,
}

impl SessionGroups {
    /// Nothing of it is kept: the list is as it begins.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct State {
    /// Format version of this layout file (`0` or `STATE_VERSION` is current; a higher number was written by a newer build).
    #[serde(default, skip_serializing_if = "is_current_state_version")]
    pub version: u32,
    /// How many times in a row a window began restoring this layout without finishing a save (`RESTORES_IN_A_ROW` or more on load means that the last restores crashed).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub restoring: u32,
    /// Which run of the session server the pane numbers belong to. After a
    /// restart of the machine the numbers mean nothing, and the layout is
    /// rebuilt with new shells in the same folders.
    pub server_id: u64,
    pub active: usize,
    pub tabs: Vec<TabState>,
    /// "light" or "dark", once the user has chosen one with the keyboard.
    pub appearance: Option<String>,
    pub font_size: Option<f32>,
    /// Where the window was when it was closed.
    pub window: Option<WindowState>,
    /// The other machines that were open, in the order of their chips.
    pub machines: Vec<String>,
    /// The machine that was in front; none is this Mac.
    pub machine: Option<String>,
    /// How the window comes when summoned, once chosen in the menu bar menu.
    pub style: Option<SummonStyle>,
    /// Whether it comes over full-screen apps, once chosen in that menu.
    pub fullscreen: Option<bool>,
    /// The edge the rail is on, once it was moved to the other.
    pub rail_side: Option<RailSide>,
    /// How far down the edge the rail is, once it was taken along it: 0 is at
    /// the top of the free part of the screen, 1 at the bottom. The middle is
    /// where it is when this is not here.
    pub rail_at: Option<f64>,
    /// How the rail puts its slots in order, once the other way was chosen (`rail-sort-mode`): "order", the order of the panes.
    /// What needs the user first is what a layout that says nothing has. A word and not the rail's own type, for this file is
    /// built in every shape and the rail only in the window's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rail_sort: Option<String>,
    /// Whether the panel at the right of the panes (the files and the changes of the project) was shown. In a layout from
    /// before the sessions had a panel of their own it is the one card, which `files_view` says was at the sessions.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub files: bool,
    /// How wide it was made in points, once it was taken by its edge, in a layout from before the panel took a share of the room. It is read as the width the panel
    /// begins with and turned into `files_ratio` at the first frame that knows its room (`workspace::files_panel::Made`), and it is written only until then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files_width: Option<f32>,
    /// What share of the room beside the list (the panes and the panel together) the panel was made, once its edge was taken: 0.5 is half, as it begins. A ratio that is
    /// not a number between 0 and 1 is none.
    #[serde(default, deserialize_with = "or_none", skip_serializing_if = "Option::is_none")]
    pub files_ratio: Option<f32>,
    /// How wide the tree of the Files tab was made in points, once its own edge was taken; none is the width it begins with.
    #[serde(default, deserialize_with = "or_none", skip_serializing_if = "Option::is_none")]
    pub files_tree_width: Option<f32>,
    /// What that panel showed when it was not the files: "changes". An older layout may say "sessions" (see `files`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files_view: Option<String>,
    /// The projects that were worked in lately, the latest first: the folders
    /// of the computer this layout is of.
    #[serde(skip_serializing_if = "Vec::is_empty", serialize_with = "folders_as_text")]
    pub projects: Vec<std::path::PathBuf>,
    /// The names the user gave to sessions that agents had (see
    /// `sessions::name_key`), so that the list of earlier sessions says what
    /// they are to him and not what was asked first in them.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub session_names: std::collections::BTreeMap<String, String>,
    /// The list of sessions was of all folders and not of the project that was shown.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub session_all: bool,
    /// The agents the list of sessions was narrowed to (by name, as the chips of the list say them).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub session_chips: Vec<String>,
    /// How the list of sessions was put in groups, and which groups were folded or ordered by hand. Not said: no groups.
    #[serde(skip_serializing_if = "SessionGroups::is_default")]
    pub session_groups: SessionGroups,
    /// The agents whose other sessions (those of no Project's folder, which Cursio did not begin) the list of All folders brings, by name as `Product::key` says them. Not said: none, and
    /// the list is of the Projects' folders and of what was begun here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub session_rest: Vec<String>,
    /// The projects whose tabs were folded into one chip in the strip (their root folders).
    #[serde(skip_serializing_if = "Vec::is_empty", serialize_with = "folders_as_text")]
    pub folded: Vec<std::path::PathBuf>,
    /// The project whose tabs the strip showed alone, by the chip at the left of the tabs (its root folder). Not said: every project's, which is what the strip always showed
    /// (`workspace/strip_scope.rs`). A project whose folder is gone is not kept.
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "some_folder_as_text")]
    pub strip_scope: Option<std::path::PathBuf>,
    /// Whether it was the screen, and not the conversation, that a pane showed when its program tells one:
    /// what the user chose last with the two words at the top of a pane.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub screen_first: bool,
    /// How wide the sidebar of vertical tabs was made, once it was taken by its edge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sidebar_width: Option<f32>,
    /// The same for the list when it stands at the RIGHT of the window (`tabs_side = "right"`, build187): each side keeps the width it was
    /// given, so a list put back at the left finds the width it had there. `sidebar_width` stays the left one, so an older file is read as it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sidebar_width_right: Option<f32>,
    /// Whether the sidebar listed only what the agents are doing (the funnel at its foot).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sidebar_activity: bool,
    /// Whether the sessions of the project were open: the group `Earlier` of the list, which is also what its drawer and the card of the strip showed (until his A1089a it was whether
    /// the panel at the left of the panes was shown). The group is gone (the past sessions are plain rows of the list, and the card of the strip is for the moment it is asked for):
    /// a layout that has the key is read without a word, like the other keys of things that went (`sidebar_split`, `earlier_open`), and nothing uses it or writes it any more.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sessions: bool,
    /// Whether the list left the past sessions of the project out (the line `Past sessions` of the menu of its funnel, `Keep in the list`). Not said while they are listed, which is
    /// what every layout has: the rows follow the live ones of their project by default.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub list_past_off: bool,
    /// How wide the panel at the left of the panes was made, once it was taken by its edge. The panel is gone (his A1089a): a layout that has the key is read without a word, like the other keys
    /// of things that went (`sidebar_split`, `sessions_folded`), and the width changes nothing; nothing writes it any more.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sessions_width: Option<f32>,
    /// Whether the Used block of the Subscriptions page (it stood at the foot of the Sessions panel until `build280_subscriptions_place`) was told for the last 30 days and not the last 7 (the switch in it).
    /// A layout written before there was a switch reads as 7 days.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub usage_month: bool,
    /// What was picked in the one search lately (see `palette::goto::Recent`), the latest first: a key for each, not a thing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub goto_recent: Vec<String>,
    /// The tabs that were closed lately, the latest first: "Reopen Closed Tab" brings the first back.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub closed_tabs: Vec<ClosedTab>,
    /// The agent that a Thread was last started or switched to in each project, the latest first, as `(the project's root folder, the
    /// agent's id)` (`workspace::agent_switch::LastAgents`): a new Thread in a project takes the agent that was used there last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub project_agents: Vec<(String, String)>,
    /// The share of the sidebar's column that the list of the tabs was given when the divider under it was dragged. The Sessions section
    /// and its divider are gone (`build130_tab_list_one_list`: the list is ONE list and its last group is `Earlier`): a layout of an older
    /// build still carries the key and is read the same, and the window neither uses it nor writes it any more.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sidebar_split: Option<f32>,
    /// Whether the Sessions section under the tabs was folded to its head. Gone with the section, like `sidebar_split`: read from a layout of an
    /// older build, never used and never written by the window.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sessions_folded: bool,
    /// Whether the last group of the list of the tabs, `Earlier`, was open in a layout of an older build. Gone with that group's own open
    /// (`build297_sessions_in_the_list`: the group is the Sessions panel's body, and `sessions` is its one flag), like `sidebar_split`: read, never
    /// used and never written by the window.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub earlier_open: bool,
    /// Which pane started which (`child -> parent`): when the server is restarted and makes new panes for the saved
    /// tabs, each child is put back under the pane its parent became.
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub parents: std::collections::HashMap<u32, u32>,
    /// Explicit disclosure choices belong to the same layout as the worker parents.
    /// No entry leaves the usual activity-based choice in effect.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub family_open: std::collections::BTreeMap<u32, bool>,
    /// The panes that are parked (`Workspace::parked_panes`), oldest first, each as a tab of one pane: what a window puts back in the pile when it
    /// comes up, or makes again with a fresh shell in the same folder when the server is new. One that cannot be read is left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parked: Vec<TabState>,
    /// The projects the person locked (their root folders): every tab of one is closed as a pinned tab is, after one ask. It is kept whether
    /// or not a tab of the project is open, and a layout from before the lock has none (`workspace/project_lock.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty", serialize_with = "folders_as_text")]
    pub locked: Vec<std::path::PathBuf>,
    /// The projects whose past sessions the person folded to their heading in the list at the side (their root folders). It is kept whether or not a tab of the project is open, and a layout
    /// from before it has none. Each computer's layout keeps its own: the same folder name on two computers is two projects (`state_path_for`).
    #[serde(default, skip_serializing_if = "Vec::is_empty", serialize_with = "folders_as_text")]
    pub past_folded: Vec<std::path::PathBuf>,
    /// The files of the Changes list that were marked as viewed, the oldest first (`ViewedTick`, `viewed_ticks` for how many). What is
    /// in the key that is not a tick (a hand wrote it, or a newer build did) is left out and the ticks round it stay, as does
    /// everything else in the file: a layout is never lost for a tick.
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "viewed_ticks")]
    pub viewed: Vec<ViewedTick>,
    /// The Threads that stopped for their agent's limit and are waited for until it resets (`workspace::limit_resume`): kept so that a
    /// window that is closed and opened again still tells of them. A reset that passed while it was closed is not told at the start.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub limit_waits: Vec<LimitWait>,
    /// The colour the person gave each project, as `(its root folder, the colour's word)` in the order of the folders (`theme::PROJECT_NAMES`
    /// are the words; `workspace/project_colour.rs`). It is kept whether or not a tab of the project is open, and a layout from before the
    /// colours has none. A word that this build does not know stays in the file until the next write and is not drawn.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub project_colours: std::collections::BTreeMap<String, String>,
    /// The tabs that are muted (`workspace/tab_mute.rs`), as the numbers of their panes: the number is what a layout names a tab by, as `parents`
    /// and `parked` do, and it is of the same run of the server as they are, so it stands or falls with `tabs` (`LAYOUT_KEYS`). A layout from
    /// before the mute has none, and a number that no tab has any more mutes nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub muted: Vec<u32>,
    /// What the list at the side keeps of each tab for its sorts and its sections (`workspace/list_sort.rs`): the section the tab is in and when it was first seen, by the numbers of its panes as
    /// `muted` is. It is of the same run of the server as `tabs`, so it stands or falls with it (`LAYOUT_KEYS`). A layout from before has none, and a number that no tab has any more names nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub list_tabs: Vec<ListTab>,
    /// The sections of the list at the side that the person made (`workspace/list_sections.rs`), by their names in the order the person gave them. It is the person's memory and not a layout, so it
    /// is none of `LAYOUT_KEYS`: a save keeps the file's list unless this process changed it. A layout from before has none, and none writes no key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub list_sections: Vec<String>,
    /// The computers whose heading in the list at the side is folded (`workspace/sidebar_computers.rs`), by their names in the order they were folded: kept as the folds of the Sessions' groups are
    /// (`session_groups`), so that a heading that was folded when the program was closed is folded when it is opened. It is this Mac's window that writes it (a computer's own layout has none), and it is the
    /// person's memory and not a layout, so it is none of `LAYOUT_KEYS`: a save keeps the file's list unless this process changed it. A computer that is gone, named by no `[[machine]]` and open no more, is
    /// left out when it is written and when it is read (`Machines::folded_names`). A layout from before has none, and none writes no key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub computers_folded: Vec<String>,
    /// The panes that are the Browser (`workspace/browser_view/pane.rs`: a tab of the Browser kind), as their numbers: a pane is a plain shell to the server, and what makes it the
    /// Browser is the window's, so the layout says which they are. The number is what a layout names a tab by, as `muted` does, and it is of the same run of the server as `tabs`
    /// is, so it stands or falls with it (`LAYOUT_KEYS`). A layout from before has none, and a number that no pane has any more makes nothing the Browser.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub browsers: Vec<u32>,
    /// The person's own pages that the Browser had open (`workspace/browser_view/native_pane/sleep.rs`): the address of each, in the order of the tabs, and which was in front, so that a restart
    /// opens them again (a page that did not load is kept as its address, and fails or loads again). It is the person's memory and not a layout, since it holds no number of a pane: it is none
    /// of `LAYOUT_KEYS`, and a save keeps the file's pages unless this process changed them. A build from before has no field for it and keeps the key as it found it (`Unknown`); a layout
    /// from before has none, none writes no key, and a key of another shape is none.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "browser_pages::read_pages")]
    pub browser_pages: Option<BrowserPages>,
    /// The plain shells that the window had made again and held back, and had not yet asked the server for when it wrote the layout (`workspace/lazy_shells.rs`), as their numbers: after a
    /// server was replaced the shells of the tabs that are not in front start a few seconds after the window is up, one at a time. The server does not have such a pane, and a window that
    /// comes back to that server could not tell it from a pane that was closed, so it let the tab go. The number is of the same run of the server as `tabs` is, so it stands or falls with it
    /// (`LAYOUT_KEYS`). A layout from before has none, and a number that no pane has any more makes nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unstarted: Vec<u32>,
    /// The command lines of `[[key_run]]` that the person said yes to, the oldest first (`workspace/key_run.rs`): the first run of a line asks once, and
    /// the answer is kept for the text of the line, here and never in the config file. A layout from before the keys that run programs has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_runs_allowed: Vec<String>,
    /// The kinds of link that open another program without asking (`vscode`, `slack`, `ssh` ...), each the scheme in lower case, in the order they were
    /// trusted. A person adds one with `Always open this kind` on the card that a click on such a link brings up, and takes one away in Settings,
    /// Terminal, Trusted links (`links/apps.rs`). It is the person's memory and not a layout, so it is none of `LAYOUT_KEYS` and a save keeps the
    /// file's list unless this process changed it; a layout from before it has none, and an empty list writes no key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trusted_link_schemes: Vec<String>,
    /// The editor that a door to the editor started last, by its word (`editor.rs`: `cursor`, `zed`, `vscode` ...): what Auto takes first when the config's
    /// `editor` is left out or says `auto`, then the editor `$VISUAL` or `$EDITOR` names, then the first that is installed. It is the person's memory and
    /// not a layout, so it is none of `LAYOUT_KEYS` and never in the config file (the person did not type it); a layout from before it has none, and none
    /// writes no key. A word that this build does not know is read as none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_editor: Option<String>,
    /// Whether the first Task that made a Worktree said so, in one line under its field (`workspace/isolation.rs`): it is said once and never again. It is the
    /// person's memory and not a layout, so it is none of `LAYOUT_KEYS` and never in the config file; a layout from before it has not said it, and false
    /// writes no key.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub task_worktree_told: bool,
    /// Where the person put the card of `Ask on the side` and how big he made it, once he took it by its head or its edges: one record for every
    /// Thread of the window (`SideCardState`). None, which is what a layout from before it has and what a double press on the head gives back,
    /// is the card where it comes: the right of its pane, as wide as its share and as high as its rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_card: Option<SideCardState>,
    /// The names that a person gave panes (`Rename pane…`, `workspace/pane_names.rs`), by the number of the pane: the window's own word for each, kept for as long as
    /// the pane is. A pane that has none is not listed, and a layout from before the names has none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub pane_names: std::collections::BTreeMap<u32, String>,
    /// The layouts that a person named for the tabs of a project (`Layouts...`, `named_layouts.rs`), and the one that a switch leaves behind for the project to be gone back to: this Computer's, as its layout
    /// file is. Each says its tabs, which pane stood where, and who each pane was (the session of a Thread, the number of a Terminal in the run of the session server that is named in the tab), so it is no
    /// part of `LAYOUT_KEYS`: it stands whatever the server does. It is the person's memory, and a save keeps the file's list unless this process changed it. A layout from before has none, and none writes no key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layouts: Vec<crate::named_layouts::Layout>,
    /// The keys of the file that this build has no field for, as they were read: a newer build wrote them (`Unknown`). The window never
    /// has them, for it builds its layout from what it knows; a save puts them in from what this process read of the file (`save_to_in`).
    #[serde(flatten)]
    pub unknown: Unknown,
    /// Whether the file had to be put right for it to be read (it was cut short, and what was whole in it was taken): set by the reading and never
    /// written; the window that restores the layout says it once, with what it had to put right itself (`mend`, b490).
    #[serde(skip)]
    pub mended: mend::FileMended,
    /// Why the file could not be read at all, when it could not (it was damaged, too big, from a newer build, or shut): set by the reading and never written, and the window that
    /// begins with no tabs because of it says so once (`Workspace::restore`). The file is kept as `NAME.bad` (or stays where it is), so no tab is lost to the next save.
    #[serde(skip)]
    pub unread: mend::FileUnread,
}

/// The keys of a layout file that this build has no field for: a newer build wrote them, and a build that is gone back to finds them where
/// they were, with what was in them, after this one has saved the layout (b1621). Not `wake`, which is the wake map that the writer keeps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unknown(serde_json::Map<String, serde_json::Value>);

impl<'de> Deserialize<'de> for Unknown {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut keys = serde_json::Map::<String, serde_json::Value>::deserialize(deserializer)?;
        keys.remove("wake");
        Ok(Unknown(keys))
    }
}

impl Serialize for Unknown {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

/// The ticks of a layout, as they are held and written again at once (`State::load_from` writes what it read before the window has
/// seen it): a key that is not a list holds none; an entry that is not a tick, or whose names cannot be a tick's, is left out while
/// the others are kept; and of what is left the NEWEST that fit in `VIEWED_MOST` and `VIEWED_MOST_BYTES` are kept, so that a layout that
/// a hand or a bug made big does not come back as one that the next start moves aside. What a window makes of the rest (a file ticked
/// twice, one file's old ticks) is `workspace::card::viewed`.
fn viewed_ticks<'de, D>(deserializer: D) -> Result<Vec<ViewedTick>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let Some(serde_json::Value::Array(entries)) = serde_json::Value::deserialize(deserializer).ok() else {
        return Ok(Vec::new());
    };
    let mut newest = Vec::new();
    let mut bytes = 0;
    for entry in entries.into_iter().rev() {
        let Ok(tick) = serde_json::from_value::<ViewedTick>(entry) else { continue };
        if !viewed_name_fits(&tick.folder) || !viewed_name_fits(&tick.path) {
            continue;
        }
        bytes += viewed_weight(&tick.folder, &tick.path);
        if newest.len() == VIEWED_MOST || bytes > VIEWED_MOST_BYTES {
            break;
        }
        newest.push(tick);
    }
    newest.reverse();
    Ok(newest)
}

/// A Thread that stopped for its agent's limit, and when the limit resets.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct LimitWait {
    /// The conversation's own id (its session), which is the same after the window has been closed and opened again; a pane's number is not.
    pub thread: String,
    /// What the Thread was called when it stopped, for a banner told after the pane's own name cannot be read.
    pub name: String,
    /// When the limit resets, in Unix seconds.
    pub resets_at: i64,
    /// Where in the Thread's rows its stop is, in this run only: the Thread that was read again from the agent has no such row, and a
    /// Thread that has gone on since (a row after it) is not told of.
    #[serde(skip)]
    pub row: Option<usize>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct WakeSection {
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    wake: std::collections::BTreeMap<String, crate::wake::WakeInfo>,
}

fn wake_store() -> &'static std::sync::Mutex<
    std::collections::HashMap<PathBuf, std::collections::BTreeMap<String, crate::wake::WakeInfo>>,
> {
    static STORE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<PathBuf, std::collections::BTreeMap<String, crate::wake::WakeInfo>>>,
    > = std::sync::OnceLock::new();
    STORE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

fn disk_wake_map(path: &std::path::Path) -> std::collections::BTreeMap<String, crate::wake::WakeInfo> {
    layout_text_at(path)
        .and_then(|text| serde_json::from_str::<WakeSection>(&text).ok())
        .map(|section| section.wake)
        .unwrap_or_default()
}

/// What each layout file was, as this process's own memory held it, the last time this process read it or wrote it (as JSON, by the
/// file's path). Another Cursio on the same data folder may write the file in between (`session_index` says one may be there, and a trial
/// window that was given the same home is one), and a save of the whole layout from this process's memory put back what that one had
/// changed (`fix150`, b451; bb #6535 and #6465). A save now leaves in the file what the other wrote where this process changed nothing
/// (`merged_layout`).
type Synced = std::sync::Mutex<std::collections::HashMap<PathBuf, serde_json::Value>>;

fn synced_store() -> &'static Synced {
    static STORE: std::sync::OnceLock<Synced> = std::sync::OnceLock::new();
    STORE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// How long the end of the program, and what takes the layout file away, wait for the layouts that were handed over to be written
/// (`State::wait_for_saves`): a disk that does not answer for longer than this does not hold the program up.
const SAVES_WAITED_FOR: std::time::Duration = std::time::Duration::from_secs(10);

/// The keys of a layout that stand or fall together: the numbers of the panes are of one run of the session server, `active` is a place in
/// `tabs`, and what is parked, closed, muted or the parent of a pane is in the same numbers. A save that changed one of them writes all of them.
const LAYOUT_KEYS: &[&str] = &["server_id", "active", "tabs", "machines", "machine", "parents", "family_open", "parked", "closed_tabs", "muted", "list_tabs", "browsers", "unstarted"];

/// What a save puts in the layout file: each key, as a unit, from `ours` where this process changed it since it last knew the file
/// (`known`), else as the `file` has it now. The marks of a restore, the version and the wake map are not the memory's to say: they are
/// left out here, and the writer puts its own. None where one of the three is not a layout at all: the save then writes `ours` as it
/// always did.
fn merged_layout(known: &serde_json::Value, ours: &serde_json::Value, file: &serde_json::Value) -> Option<serde_json::Value> {
    let (known, ours, file) = (known.as_object()?, ours.as_object()?, file.as_object()?);
    let changed = |key: &str| ours.get(key) != known.get(key);
    let layout_changed = LAYOUT_KEYS.iter().any(|key| changed(key));
    let keys: std::collections::BTreeSet<&String> = ours.keys().chain(known.keys()).chain(file.keys()).collect();
    let mut merged = serde_json::Map::new();
    for key in keys {
        if matches!(key.as_str(), "version" | "restoring" | "wake") {
            continue;
        }
        let ours_say = if LAYOUT_KEYS.contains(&key.as_str()) { layout_changed } else { changed(key) };
        if let Some(value) = if ours_say { ours.get(key) } else { file.get(key) } {
            merged.insert(key.clone(), value.clone());
        }
    }
    Some(serde_json::Value::Object(merged))
}

impl State {
    pub fn load() -> State {
        State::load_for(None)
    }

    /// The layout kept for a machine: this Mac, or one named in the config.
    pub fn load_for(machine: Option<&str>) -> State {
        State::load_from(&state_path_for(machine))
    }

    /// Records the last known `(mac, broadcast)` for `machine` in `state.json` when a connection to it succeeds.
    pub fn remember_wake(machine: &str, info: crate::wake::WakeInfo) {
        State::remember_wake_in(&state_path(), machine, info);
    }

    pub fn remember_wake_in(path: &std::path::Path, machine: &str, info: crate::wake::WakeInfo) {
        let name = machine.trim();
        if name.is_empty() {
            return;
        }
        // This reads the layout file and writes it again, as the thread that writes the layouts does for each of them: not both at once.
        let _alone = layout_writer::exclusive();
        {
            let mut store = wake_store().lock().unwrap_or_else(|e| e.into_inner());
            let entry = store
                .entry(path.to_path_buf())
                .or_insert_with(|| disk_wake_map(path));
            entry.insert(name.to_string(), info);
        }
        // A layout that cannot be read whole is written again with what can be, and what was left out is kept beside it first,
        // as a save does (`save_to_with`): the wake map must not be the reason that a person's tabs are gone.
        keep_what_cannot_be_read(path);
        let existing = layout_text_at(path)
            .and_then(|text| serde_json::from_str::<State>(&text).ok().or_else(|| read_what_can_be_read(&text)))
            .filter(|state| state.version <= STATE_VERSION)
            .unwrap_or_default();
        let clean = State { version: 0, restoring: 0, ..existing };
        let _ = write_state_file(path, &clean, &mut |file, bytes| std::io::Write::write_all(file, bytes));
    }

    /// Returns the last known `(mac, broadcast)` recorded for `machine` in `state.json`.
    pub fn wake_for(machine: &str) -> Option<crate::wake::WakeInfo> {
        State::wake_from(&state_path(), machine)
    }

    pub fn wake_from(path: &std::path::Path, machine: &str) -> Option<crate::wake::WakeInfo> {
        let name = machine.trim();
        if name.is_empty() {
            return None;
        }
        let mut store = wake_store().lock().unwrap_or_else(|e| e.into_inner());
        let entry = store
            .entry(path.to_path_buf())
            .or_insert_with(|| disk_wake_map(path));
        if let Some(info) = entry.get(name).cloned() {
            return Some(info);
        }
        let fresh = disk_wake_map(path);
        let found = fresh.get(name).cloned();
        *entry = fresh;
        found
    }

    fn load_from(path: &std::path::Path) -> State {
        State::load_from_in(path, synced_store())
    }

    /// `load_from`, with what this process knows of the file kept in `synced` (a test of two Cursios on one file gives each its own).
    fn load_from_in(path: &std::path::Path, synced: &Synced) -> State {
        let mut said = None;
        let state = State::read_from(path, &mut said, synced);
        // A file that was not read (none, or one that was set aside) is known as the layout that the window begins with.
        if let Some(known) = said.or_else(|| serde_json::to_value(&state).ok()) {
            synced.lock().unwrap_or_else(|e| e.into_inner()).insert(path.to_path_buf(), known);
        }
        state
    }

    /// The layout in the file at `path`, as the window is to have it. `said` is given what the file said (as JSON) when it was read: the
    /// window's memory differs from it where the read puts things right (the projects, see `migrate_projects`), and the first save then
    /// writes what was put right, as it always did. A file that another program holds for longer than the read waits (`layout_bytes`) is the
    /// layout that `synced` says this process knew of it, where it knew one, and the file is left as it is.
    fn read_from(path: &std::path::Path, said: &mut Option<serde_json::Value>, synced: &Synced) -> State {
        let meta = match std::fs::metadata(path) {
            Ok(meta) => meta,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return State::default(),
            Err(error) => {
                keep_what_cannot_be_read(path);
                return State::unread_for(crate::io_words::why(&error));
            }
        };
        if meta.len() > STATE_MOST_BYTES {
            move_aside_bad(path);
            return State::unread_for(tr!("the file is too big").to_string());
        }
        let bytes = match layout_bytes(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                // Held past the wait: a window that began empty would save over the layout that is still in the file (b1625).
                if let Some(state) = State::known_of(path, synced, said) {
                    return state;
                }
                keep_what_cannot_be_read(path);
                return State::unread_for(crate::io_words::why(&error));
            }
        };
        let Some(text) = layout_text(bytes) else {
            move_aside_bad(path);
            return State::unread_for(tr!(crate::io_words::NOT_TEXT_WORDS).to_string());
        };
        let whole = serde_json::from_str::<State>(&text).ok();
        let read_whole = whole.is_some();
        // A text that stops in the middle of a value (a crash or a full disk cut the write) is closed where it was whole, and the tabs before the cut stay.
        let mut cut = false;
        let found = whole.or_else(|| read_what_can_be_read(&text)).or_else(|| {
            cut = true;
            mend::close_cut(&text).and_then(|closed| read_what_can_be_read(&closed))
        });
        let state = match found {
            Some(state) if state.version <= STATE_VERSION => state,
            found => {
                move_aside_bad(path);
                let why = if found.is_some() { tr!("it was saved by a newer Cursio") } else { tr!("the file is damaged") };
                return State::unread_for(why.to_string());
            }
        };
        // A layout that was begun and not saved over once is no loop: a window that was killed, or lost its power, in the first moments after it began leaves the
        // mark behind through no fault of the layout, and a whole layout was moved aside for it. It is the second start in a row that did not get as far as a save
        // that is told to be a loop (`RESTORES_IN_A_ROW`).
        if state.restoring >= RESTORES_IN_A_ROW {
            move_aside_bad(path);
            return State::unread_for(tr!("the last two starts stopped before the tabs were back").to_string());
        }
        if let Ok(section) = serde_json::from_str::<WakeSection>(&text) {
            wake_store()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(path.to_path_buf(), section.wake);
        }
        if !read_whole {
            // The line below writes the file again with only what was read: what was left out stays in the copy.
            keep_what_cannot_be_read(path);
        }
        let mut marked = state.clone();
        marked.restoring = state.restoring.saturating_add(1);
        let _ = write_state_file(path, &marked, &mut |file, bytes| std::io::Write::write_all(file, bytes));
        let mut state = State { version: 0, restoring: 0, mended: mend::FileMended(usize::from(cut)), ..state };
        *said = serde_json::to_value(&state).ok();
        // What a saved project list holds is brought to the project's own root (copies of a project are not projects).
        state.migrate_projects(crate::procinfo::home().as_deref());
        state
    }

    /// What a window begins with when its layout file could not be read: no tabs, and the cause, which the window says once (`unread`). The file was kept by the caller.
    fn unread_for(why: String) -> State {
        State { unread: mend::FileUnread(Some(why)), ..State::default() }
    }

    /// The layout that this process read or wrote last of the file at `path`, for a window that is to have the layout of a file that cannot be
    /// read now: none where it read and wrote nothing of it. `said` is given the same layout as JSON, as a read gives it.
    fn known_of(path: &std::path::Path, synced: &Synced, said: &mut Option<serde_json::Value>) -> Option<State> {
        let known = synced.lock().unwrap_or_else(|e| e.into_inner()).get(path).cloned()?;
        let state: State = serde_json::from_value(known.clone()).ok()?;
        *said = Some(known);
        let mut state = State { version: 0, restoring: 0, mended: Default::default(), ..state };
        state.migrate_projects(crate::procinfo::home().as_deref());
        Some(state)
    }

    /// Rewrites copy roots in saved project lists and `kept_with` links to their main project roots, deduplicating in order
    /// while leaving pane working folders untouched. The window waits for this before there is a window, so the disk is asked about all the
    /// folders together and for no longer than a moment in all (`projects::mains_within`): a folder on a share that is gone stays as it was saved.
    pub fn migrate_projects(&mut self, home: Option<&std::path::Path>) {
        let mut named = self.saved_folders();
        named.sort();
        named.dedup();
        let within = if cfg!(any(test, test_support)) { std::time::Duration::from_secs(5) } else { crate::projects::FOLDER_WITHIN };
        let (mains, real_home) = crate::projects::mains_within(&named, home, within);
        self.migrate_projects_by(home, &mains, real_home.as_deref());
    }

    /// Every folder that the layout names and that may be a copy of a project: the projects, the ones that are folded and locked, the strip's scope, the folders that carry a colour and the ones that tabs were kept with.
    fn saved_folders(&self) -> Vec<std::path::PathBuf> {
        let kept = |kept_with: &Option<String>| kept_with.as_deref().map(std::path::PathBuf::from);
        self.projects
            .iter()
            .chain(&self.folded)
            .chain(&self.locked)
            .chain(&self.past_folded)
            .chain(&self.strip_scope)
            .cloned()
            .chain(self.project_colours.keys().map(std::path::PathBuf::from))
            .chain(self.tabs.iter().filter_map(|tab| kept(&tab.kept_with)))
            .chain(self.closed_tabs.iter().filter_map(|closed| kept(&closed.kept_with)))
            .collect()
    }

    /// `migrate_projects` with the main project of each folder as the disk said it (`mains`) and where the home folder is for real: a folder that is not in `mains` was not answered, and stays as it was saved.
    fn migrate_projects_by(
        &mut self,
        home: Option<&std::path::Path>,
        mains: &std::collections::HashMap<std::path::PathBuf, std::path::PathBuf>,
        real_home: Option<&std::path::Path>,
    ) {
        let main_of = |path: &std::path::Path| mains.get(path).cloned().unwrap_or_else(|| path.to_path_buf());
        let is_home = |main: &std::path::Path| home.into_iter().chain(real_home).any(|home| crate::os_fs::same_place(home, main));
        let mut projects: Vec<std::path::PathBuf> = Vec::with_capacity(self.projects.len());
        for path in self.projects.drain(..) {
            let main = main_of(&path);
            // The root of a disk is no project: `/` on a Unix, and `C:\` on Windows, where `/` is looked at as the root of the current disk.
            let is_root = main.has_root() && main.parent().is_none();
            if !is_root && !is_home(&main) && !projects.iter().any(|known| crate::os_fs::same_place(known, &main)) {
                projects.push(main);
            }
        }
        self.projects = projects;
        let mut folded: Vec<std::path::PathBuf> = Vec::with_capacity(self.folded.len());
        for path in self.folded.drain(..) {
            let main = main_of(&path);
            if !folded.iter().any(|known| crate::os_fs::same_place(known, &main)) {
                folded.push(main);
            }
        }
        self.folded = folded;
        // The strip's scope is of the project too: one that was picked in a copy of it is the project itself.
        self.strip_scope = self.strip_scope.take().map(|path| main_of(&path));
        // A lock is of the project, so a lock that was set in a copy of it is the lock of the project itself.
        let mut locked: Vec<std::path::PathBuf> = Vec::with_capacity(self.locked.len());
        for path in self.locked.drain(..) {
            let main = main_of(&path);
            if !locked.iter().any(|known| crate::os_fs::same_place(known, &main)) {
                locked.push(main);
            }
        }
        self.locked = locked;
        // The fold of a project's past sessions is of the project too, and a copy's is the project's own.
        let mut past_folded: Vec<std::path::PathBuf> = Vec::with_capacity(self.past_folded.len());
        for path in self.past_folded.drain(..) {
            let main = main_of(&path);
            if !past_folded.iter().any(|known| crate::os_fs::same_place(known, &main)) {
                past_folded.push(main);
            }
        }
        self.past_folded = past_folded;
        // A colour is of the project too: one that was given in a copy of it is the project's own, and where two copies say different things
        // the first of them (in the order of the folders) stays.
        let mut project_colours = std::collections::BTreeMap::new();
        for (path, colour) in std::mem::take(&mut self.project_colours) {
            let main = main_of(std::path::Path::new(&path));
            project_colours.entry(main.to_string_lossy().into_owned()).or_insert(colour);
        }
        self.project_colours = project_colours;
        for tab in &mut self.tabs {
            if let Some(kept) = tab.kept_with.as_deref() {
                let main = main_of(std::path::Path::new(kept));
                tab.kept_with = Some(main.to_string_lossy().into_owned());
            }
        }
        for closed in &mut self.closed_tabs {
            if let Some(kept) = closed.kept_with.as_deref() {
                let main = main_of(std::path::Path::new(kept));
                closed.kept_with = Some(main.to_string_lossy().into_owned());
            }
        }
    }

    /// Writes through a temporary file, so that a crash cannot leave half a
    /// file behind. The caller waits for the disk, however long it takes: this is the save for what goes on to need the file (the end of
    /// the program). It is written by the thread that writes the layouts (`save_later`), after what was handed over before it.
    pub fn save_for(&self, machine: Option<&str>) -> std::io::Result<()> {
        layout_writer::write_and_wait(state_path_for(machine), self.clone())
    }

    /// Hands this layout to the thread that writes the layout files and goes on, for the saves that the window makes while it runs (b1626):
    /// the write waits for the disk twice over (the file, and the rename that a virus scanner may hold up), and on the thread that draws the
    /// window that was most of a second. Of the layouts handed over while one is being written only the newest is written after it. A write
    /// that fails is told by `last_save_failed`, and `wait_for_saves` waits for the thread.
    pub fn save_later(&self, machine: Option<&str>) {
        layout_writer::hand_over(state_path_for(machine), self.clone());
    }

    /// Whether the last layout handed over for the file of `machine` (`save_later`) was not written, until another is handed over.
    pub fn last_save_failed(machine: Option<&str>) -> bool {
        layout_writer::failed(&state_path_for(machine))
    }

    /// Why the last layout handed over for the file of `machine` was not written, in words that go after a colon, the first time this is asked
    /// after the write failed and not again until a write has gone through and another has failed: the window says it once, a moment after the
    /// thread has had its try (`Workspace::tell_unsaved_layout`).
    pub fn save_failure_to_tell(machine: Option<&str>) -> Option<String> {
        layout_writer::failure_to_tell(&state_path_for(machine))
    }

    /// Waits until what was handed over (`save_later`) is written or has failed, for a few seconds at most: before what ends the program
    /// without a save of its own to wait for, and before what takes the file away, which must not find a write still to come.
    pub fn wait_for_saves() {
        layout_writer::wait(SAVES_WAITED_FOR);
    }

    pub fn save_to(&self, path: &std::path::Path) -> std::io::Result<()> {
        self.save_to_with(path, &mut |file, bytes| std::io::Write::write_all(file, bytes))
    }

    fn save_to_with(
        &self,
        path: &std::path::Path,
        write_bytes: &mut dyn FnMut(&mut std::fs::File, &[u8]) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        self.save_to_in(path, write_bytes, synced_store())
    }

    /// `save_to_with`, with what this process knows of the file kept in `synced`. What another Cursio wrote to the file since this one
    /// last read or wrote it stays wherever this memory changed nothing (`merged_layout`): a toggle of the other is not put back.
    fn save_to_in(
        &self,
        path: &std::path::Path,
        write_bytes: &mut dyn FnMut(&mut std::fs::File, &[u8]) -> std::io::Result<()>,
        synced: &Synced,
    ) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        keep_what_cannot_be_read(path);
        let known = synced.lock().unwrap_or_else(|e| e.into_inner()).get(path).cloned();
        // The keys of a newer layout that this process read are not in the memory of a window (it builds its layout from the fields it
        // has): it is given them from what was read, or `merged_layout` would take their absence for the window's own doing and a save
        // would take them out of the file (b1621).
        let unknown = if self.unknown.0.is_empty() {
            known.as_ref().and_then(|known| serde_json::from_value::<State>(known.clone()).ok()).map(|read| read.unknown).unwrap_or_default()
        } else {
            self.unknown.clone()
        };
        let clean = State { version: 0, restoring: 0, unknown, ..self.clone() };
        let ours = serde_json::to_value(&clean).map_err(std::io::Error::other)?;
        let to_write = known.and_then(|known| clean.with_what_the_file_has_now(path, &known, &ours)).unwrap_or(clean);
        write_state_file(path, &to_write, write_bytes)?;
        synced.lock().unwrap_or_else(|e| e.into_inner()).insert(path.to_path_buf(), ours);
        Ok(())
    }

    /// This memory, with what the file at `path` says now where this memory changed nothing since `known`. None where the file is not a
    /// layout that this build reads (missing, too big, not JSON, from a newer build, or one that does not come out as a layout): the save
    /// then writes the memory whole, as it always did.
    fn with_what_the_file_has_now(&self, path: &std::path::Path, known: &serde_json::Value, ours: &serde_json::Value) -> Option<State> {
        if std::fs::metadata(path).ok()?.len() > STATE_MOST_BYTES {
            return None;
        }
        let file: serde_json::Value = serde_json::from_str(&layout_text_at(path)?).ok()?;
        if file.get("version").and_then(serde_json::Value::as_u64).is_some_and(|version| version > u64::from(STATE_VERSION)) {
            return None;
        }
        let state: State = serde_json::from_value(merged_layout(known, ours, &file)?).ok()?;
        Some(State { version: 0, restoring: 0, ..state })
    }
}

fn write_state_file(
    path: &std::path::Path,
    state: &State,
    write_bytes: &mut dyn FnMut(&mut std::fs::File, &[u8]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use crate::os_fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    // A tab split so many times over that its file could not be read back is written as a shallower tree of the same panes (`MOST_SPLITS_DEEP`).
    let readable;
    let state = if state.tabs.iter().chain(&state.parked).any(|tab| tab.root.splits_deep() > MOST_SPLITS_DEEP) {
        let mut kept = state.clone();
        for tab in kept.tabs.iter_mut().chain(kept.parked.iter_mut()) {
            tab.root = tab.root.readable();
        }
        readable = kept;
        &readable
    } else {
        state
    };
    // A link at the path (the layout kept in a repository of dotfiles) stays a link: the new file takes the place of the one that it
    // points at (`atomic_file::resolved`). What is kept by the path itself (the wake map) is still kept by that.
    let target = crate::atomic_file::resolved(path)?;
    let parent = target.parent().unwrap_or_else(|| std::path::Path::new("."));
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(parent)?;
    // The pieces that a crash cut off carry the number of a process that is gone, so no save makes the same name again: the first
    // save of this run takes them away (`atomic_file::clean_after_crashes`).
    crate::atomic_file::clean_after_crashes(&target);
    let wake_map = {
        let mut map = disk_wake_map(path);
        if let Some(in_mem) = wake_store()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(path)
        {
            for (k, v) in in_mem {
                map.insert(k.clone(), v.clone());
            }
        }
        map
    };
    let text = if wake_map.is_empty() {
        serde_json::to_string_pretty(state).map_err(std::io::Error::other)?
    } else {
        let mut val = serde_json::to_value(state).map_err(std::io::Error::other)?;
        if let serde_json::Value::Object(ref mut obj) = val {
            obj.insert(
                "wake".to_string(),
                serde_json::to_value(&wake_map).map_err(std::io::Error::other)?,
            );
        }
        serde_json::to_string_pretty(&val).map_err(std::io::Error::other)?
    };
    // The next start sets a layout of more than `STATE_MOST_BYTES` aside whole, without reading it (`move_aside_bad`), and begins with no tabs. One that is that big is not written, then:
    // the layout that is in the file stays, and it is read.
    if text.len() as u64 > STATE_MOST_BYTES {
        return Err(std::io::Error::other(tr_f!(
            "the layout is {size} MB, more than the {most} MB that is read back, so it is not written and the one that is in the file stays",
            size = text.len() >> 20,
            most = STATE_MOST_BYTES >> 20
        )));
    }
    let mode = std::fs::metadata(&target)
        .ok()
        .map(|meta| meta.permissions().mode() & 0o777)
        .unwrap_or(0o600);
    let stem = target.file_name().and_then(|name| name.to_str()).unwrap_or("state.json");
    // The piece has the file's name and a little more; a name that is as long as a name can be is cut at a whole letter so that it fits.
    let ending = format!(".{}-{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    let temporary = parent.join(format!("{}{ending}", crate::atomic_file::piece_stem(stem, ending.len())));
    let _ = std::fs::remove_file(&temporary);
    let written = (|| -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&temporary)?;
        write_bytes(&mut file, text.as_bytes())?;
        file.sync_all()?;
        crate::os_fs::rename_over(&temporary, &target)
    })();
    if written.is_err() {
        // A program that holds the new file (a virus scanner on Windows) keeps it from being taken away: it is asked for again at the next write.
        crate::atomic_file::take_away(&temporary);
    }
    written
}

/// A layout that is not to be read again (too big, not text, not a layout, newer than this build, or one that a restore began and did
/// not end) is moved to `state.json.bad` without being read, and the next start begins clean. A link is not moved: it stays where it
/// is and so does the file it points at, which may be the person's own in a repository, and what is in it is copied; the next save
/// writes the new layout where the link points.
fn move_aside_bad(path: &std::path::Path) {
    let _ = crate::atomic_file::set_aside(path, crate::atomic_file::Aside::Move);
}

/// The text of a layout file, as the layout is read from it: none where the bytes are not UTF-8. The three bytes that a Windows editor puts
/// in front of the text (and PowerShell 5.1, told `-Encoding UTF8`) are not a part of it: a layout that was whole was set aside whole for
/// them, with the person's tabs in it (`os_fs::drop_text_mark`). A Unix reads what it always read. Every reader of the layout file reads it
/// so, the one that begins a window and the ones of a running window (a save, the wake map, the copy that keeps what cannot be read):
/// a window that took the mark off at its start and refused it a minute later, once the person had saved the file in an editor, wrote
/// that file's tabs away (b1625).
fn layout_text(bytes: Vec<u8>) -> Option<String> {
    let mut text = String::from_utf8(bytes).ok()?;
    crate::os_fs::drop_text_mark(&mut text);
    Some(text)
}

/// How long a read of the layout file is asked again while another program holds it, and how often: far longer than a virus scanner or
/// another Cursio's save holds a file, and short enough for a file that is held for good not to hold up a start for long (b1625).
const HELD_FOR: std::time::Duration = std::time::Duration::from_millis(500);
const HELD_STEP: std::time::Duration = std::time::Duration::from_millis(10);

/// `HELD_FOR`, but for a test that gives its own thread another: a holder that lets go after a time of the test's choosing is waited for as
/// long as it takes, which a machine that is loaded does not keep to a number of milliseconds (a holder's thread was late by half a second).
fn held_for() -> std::time::Duration {
    #[cfg(any(test, test_support))]
    if let Some(patience) = PATIENCE_OF_THIS_THREAD.with(std::cell::Cell::get) {
        return patience;
    }
    HELD_FOR
}

#[cfg(any(test, test_support))]
thread_local! {
    static PATIENCE_OF_THIS_THREAD: std::cell::Cell<Option<std::time::Duration>> = const { std::cell::Cell::new(None) };
}

/// Whether a refusal to read is one that a moment mends, as `os_fs::rename_over` asks of the refusals it gets: another program holds the
/// file (`in use` and `locked`, 32 and 33), or it is being put over (`access denied`). Only a Windows holds a file so: a Unix reads what
/// is there, and what it says is what it says.
fn held_for_a_moment(error: &std::io::Error) -> bool {
    cfg!(windows) && (error.kind() == std::io::ErrorKind::PermissionDenied || matches!(error.raw_os_error(), Some(32 | 33)))
}

/// `ask`, asked again after a short wait for as long as its refusal is one that `held` says a moment mends and `patience` lasts. The answer
/// of the last ask is the answer.
fn again_while_held<T>(
    mut ask: impl FnMut() -> std::io::Result<T>,
    held: impl Fn(&std::io::Error) -> bool,
    patience: std::time::Duration,
    step: std::time::Duration,
) -> std::io::Result<T> {
    let began = std::time::Instant::now();
    loop {
        match ask() {
            Err(error) if held(&error) && began.elapsed() < patience => std::thread::sleep(step),
            done => return done,
        }
    }
}

/// The bytes of the layout file at `path`: the one read that every reader of the file makes, which is asked again while another program
/// holds the file (`HELD_FOR`). A start that took a file held for a moment for a layout that is not there began with an empty window
/// and saved over the tabs (b1625).
fn layout_bytes(path: &std::path::Path) -> std::io::Result<Vec<u8>> {
    again_while_held(|| std::fs::read(path), held_for_a_moment, held_for(), HELD_STEP)
}

/// The text of the layout file at `path` as a layout is read from it (`layout_text`): none where it cannot be read or is not text.
fn layout_text_at(path: &std::path::Path) -> Option<String> {
    layout_bytes(path).ok().and_then(layout_text)
}

/// A layout file that cannot be read, or is not what this build reads (a newer one wrote it, or a crash cut it), would be taken
/// away by the save that comes next, with the person's tabs in it: it is kept once as `NAME.json.bad` (a copy that is there is
/// replaced, so there is never a pile) and that is said on standard error.
fn keep_what_cannot_be_read(path: &std::path::Path) {
    let unreadable = match std::fs::metadata(path) {
        Ok(meta) if meta.len() > STATE_MOST_BYTES => true,
        Ok(_) => match layout_bytes(path) {
            Ok(bytes) => layout_text(bytes)
                .and_then(|text| serde_json::from_str::<State>(&text).ok())
                .filter(|state| state.version <= STATE_VERSION)
                .is_none(),
            Err(error) => error.kind() != std::io::ErrorKind::NotFound,
        },
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    };
    if !unreadable {
        return;
    }
    let _ = crate::atomic_file::set_aside(path, crate::atomic_file::Aside::Copy);
}

/// A word that this build has never heard of (a newer build's agent) is no word: for a field that something else in the record says
/// again. Not for a setting that only that word holds, which is left out with the rest by `read_what_can_be_read`, with a copy kept.
fn or_none<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    Ok(serde_json::Value::deserialize(deserializer).ok().and_then(|value| serde_json::from_value(value).ok()))
}

/// The entries of the list at `key` that read as a `T`, in their order: an entry that does not is left out and the rest stay. What is at the
/// key and is no list is left as it is, for the key to be judged as a whole.
fn keep_the_entries_that_read<T: serde::de::DeserializeOwned>(layout: &mut serde_json::Map<String, serde_json::Value>, key: &str) {
    if let Some(serde_json::Value::Array(entries)) = layout.get_mut(key) {
        entries.retain(|entry| serde_json::from_value::<T>(entry.clone()).is_ok());
    }
}

/// What can be read of a layout that is not all in words this build knows: a newer build wrote a kind of pane, a way for the window
/// to come or an agent that this one has never heard of, or a value changed its type. One tab that cannot be read is left out and the
/// others stay; so is an agent's record of a pane, one entry of the closed tabs, of the waits for a limit and of the muted tabs, and a
/// key of the layout; the person's other tabs are worth more than the one that
/// is not understood, and a layout that fell whole to nothing for one word was the worse way. Only when the text is not JSON, or not
/// an object, is there nothing to read. The caller keeps the file as it was before it writes what was read (`keep_what_cannot_be_read`).
fn read_what_can_be_read(text: &str) -> Option<State> {
    use serde_json::Value;
    let mut layout: Value = serde_json::from_str(text).ok()?;
    let object = layout.as_object_mut()?;
    let in_front = object.get("active").and_then(Value::as_u64).map_or(0, |at| at as usize);
    let mut in_front_now = None;
    if let Some(Value::Array(tabs)) = object.get_mut("tabs") {
        for tab in tabs.iter_mut() {
            if let Some(Value::Object(agents)) = tab.get_mut("agents") {
                agents.retain(|_, agent| serde_json::from_value::<SavedAgent>(agent.clone()).is_ok());
            }
            // A float that is not understood is one pane that is not floating, not a tab that is lost.
            if let Some(Value::Array(floats)) = tab.get_mut("floats") {
                floats.retain(|float| serde_json::from_value::<FloatState>(float.clone()).is_ok());
            }
        }
        let readable: Vec<bool> = tabs.iter().map(|tab| serde_json::from_value::<TabState>(tab.clone()).is_ok()).collect();
        // The tab in front keeps being the one in front when others before it went; when it went itself, the one after it is (the last
        // one, when none is after it).
        let before = readable.iter().take(in_front).filter(|readable| **readable).count();
        in_front_now = Some(before.min(readable.iter().filter(|readable| **readable).count().saturating_sub(1)));
        let mut readable = readable.into_iter();
        tabs.retain(|_| readable.next().unwrap_or(false));
    }
    if let Some(at) = in_front_now {
        object.insert("active".to_string(), Value::from(at));
    }
    if let Some(Value::Array(parked)) = object.get_mut("parked") {
        for card in parked.iter_mut() {
            if let Some(Value::Object(agents)) = card.get_mut("agents") {
                agents.retain(|_, agent| serde_json::from_value::<SavedAgent>(agent.clone()).is_ok());
            }
        }
        parked.retain(|card| serde_json::from_value::<TabState>(card.clone()).is_ok());
    }
    // These lists are read entry by entry, as the tabs are: one entry that cannot be read costs that entry and not the list (b1622).
    keep_the_entries_that_read::<ClosedTab>(object, "closed_tabs");
    keep_the_entries_that_read::<LimitWait>(object, "limit_waits");
    keep_the_entries_that_read::<u32>(object, "muted");
    keep_the_entries_that_read::<u32>(object, "unstarted");
    keep_the_entries_that_read::<ListTab>(object, "list_tabs");
    keep_the_entries_that_read::<String>(object, "list_sections");
    keep_the_entries_that_read::<crate::named_layouts::Layout>(object, "layouts");
    let keys: Vec<String> = object.keys().cloned().collect();
    for key in keys {
        let alone = Value::Object(std::iter::once((key.clone(), object[&key].clone())).collect());
        if serde_json::from_value::<State>(alone).is_err() {
            object.remove(&key);
        }
    }
    serde_json::from_value(layout).ok()
}

#[cfg(test)]
mod ensure_tests;

#[cfg(test)]
mod font_tests;

#[cfg(any(test, test_support))]
mod window_tests;

#[cfg(test)]
mod window_place_tests;

#[cfg(test)]
mod unstarted_state_tests;

#[cfg(test)]
mod browser_pages_state_tests;

#[cfg(any(test, test_support))]
pub mod restore_state_tests;

#[cfg(test)]
mod restore_config_tests;

#[cfg(test)]
mod restore_state2_tests;

#[cfg(test)]
mod restore_leftovers_tests;

// The thread that writes the layout file, so that a save does not hold up the window (b1626).
mod layout_writer;
// The person's pages that the Browser had open, which a restart opens again (`State::browser_pages`).
mod browser_pages;
pub use browser_pages::BrowserPages;
// How each page was looked at is read by the window's Browser, which a headless build has not.
#[allow(unused_imports)]
pub use browser_pages::PageLook;
#[cfg(test)]
mod layout_writer_tests;

#[cfg(test)]
mod restore_config2_tests;

#[cfg(test)]
mod restore_state3_tests;

#[cfg(test)]
mod restore_config3_tests;

#[cfg(test)]
mod restore_state4_tests;

#[cfg(test)]
mod restore_config4_tests;

#[cfg(test)]
mod restore_odd_paths_tests;

#[cfg(test)]
mod restore_marker_tests;

#[cfg(test)]
mod park_state_tests;
#[cfg(test)]
mod viewed_state_tests;

#[cfg(test)]
mod ui_scale_note_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn state_folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-state-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_state_file_that_cannot_be_read_is_kept_before_the_next_save_replaces_it() {
        let dir = state_folder("bad");
        let (path, bad) = (dir.join("state.json"), dir.join("state.json.bad"));
        // Bytes that are not text at all.
        std::fs::write(&path, [0xff, 0xfe, b'{', 0x80]).unwrap();
        assert_eq!(State::load_from(&path), State::default());
        State::default().save_to(&path).unwrap();
        assert_eq!(std::fs::read(&bad).unwrap(), [0xff, 0xfe, b'{', 0x80], "the old file is not kept");
        assert!(serde_json::from_str::<State>(&std::fs::read_to_string(&path).unwrap()).is_ok());
        // Saved again: what is there is good, and is not copied over what was kept.
        State::default().save_to(&path).unwrap();
        assert_eq!(std::fs::read(&bad).unwrap(), [0xff, 0xfe, b'{', 0x80]);
        // A cut file takes the place of the kept one: one copy and not a pile.
        std::fs::write(&path, "{ \"sessions\": tr").unwrap();
        assert_eq!(State::load_from(&path), State::default());
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), "{ \"sessions\": tr");
        State::default().save_to(&path).unwrap();
        let mut names: Vec<String> =
            std::fs::read_dir(&dir).unwrap().filter_map(|entry| entry.ok()?.file_name().into_string().ok()).collect();
        names.sort();
        assert_eq!(names, ["state.json", "state.json.bad"]);
        // No file, no copy.
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&bad).unwrap();
        assert_eq!(State::load_from(&path), State::default());
        State::default().save_to(&path).unwrap();
        assert!(!bad.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn state_load_and_save_harden_against_future_versions_huge_files_concurrent_writes_full_disk_and_restore_loops() {
        let dir = state_folder("hardened");
        let (path, bad) = (dir.join("state.json"), dir.join("state.json.bad"));

        // 1. Missing folder: load returns default, save creates the folder.
        let nested = dir.join("missing/sub/state.json");
        assert_eq!(State::load_from(&nested), State::default());
        State { server_id: 11, ..State::default() }.save_to(&nested).unwrap();
        assert_eq!(State::load_from(&nested).server_id, 11);

        // 2. Future version: moved aside to .bad and starts clean.
        std::fs::write(&path, r#"{"version":99,"server_id":42}"#).unwrap();
        assert_eq!(State::load_from(&path), State::default());
        assert!(bad.exists() && !path.exists());
        assert!(std::fs::read_to_string(&bad).unwrap().contains(r#""version":99"#));

        // 3. Huge file (> STATE_MOST_BYTES): moved aside without reading into memory, starts clean.
        let huge_file = std::fs::File::create(&path).unwrap();
        huge_file.set_len(STATE_MOST_BYTES + 1024).unwrap();
        assert_eq!(State::load_from(&path), State::default());
        assert_eq!(std::fs::metadata(&bad).unwrap().len(), STATE_MOST_BYTES + 1024);

        // 4. Two windows writing at once do not share a staging file or corrupt the result.
        std::thread::scope(|scope| {
            for id in 1..=8_u64 {
                let path = &path;
                scope.spawn(move || {
                    for _ in 0..10 {
                        State { server_id: id, ..State::default() }.save_to(path).unwrap();
                    }
                });
            }
        });
        let loaded = State::load_from(&path);
        assert!((1..=8).contains(&loaded.server_id));

        // 5. Full disk (`StorageFull` during temp write) leaves the old state.json intact and cleans up the temp file.
        State { server_id: 77, ..State::default() }.save_to(&path).unwrap();
        let err = State { server_id: 88, ..State::default() }
            .save_to_with(&path, &mut |_, _| Err(std::io::Error::from(std::io::ErrorKind::StorageFull)))
            .unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::StorageFull);
        assert_eq!(State::load_from(&path).server_id, 77, "old state.json must remain intact on full disk");
        let leftovers: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|name| name.ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "temporary staging file must be cleaned up on failure: {leftovers:?}");

        // 6. Restore loop: each load marks the file on disk (`restoring`, one more each time); a save takes the mark off. Mended to the new fact (a layout was set aside whole by ONE
        // start that was cut short by a kill): the load that finds `RESTORES_IN_A_ROW` marks moves the state file aside to `.bad` and starts clean, and one that finds fewer restores.
        State { server_id: 55, ..State::default() }.save_to(&path).unwrap();
        assert_eq!(State::load_from(&path).server_id, 55, "first load restores normally");
        // Simulate a crash during restore before `save_to` runs: the second load sees one mark and restores the layout again.
        assert_eq!(State::load_from(&path).server_id, 55, "one start that was cut short is no loop");
        // The third finds two.
        assert_eq!(State::load_from(&path), State::default(), "the third load after two crashes must break the restore loop");
        assert!(!path.exists() && bad.exists(), "looping state file must be moved aside to .bad");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_layout_from_the_days_the_overview_was_remembered_is_read_whole_and_its_word_is_kept_as_it_was() {
        // What a Cursio that remembered how the overview was laid out kept: the word `overview` among the rest, whichever form it named,
        // among them the List, the Timeline and the Grid, which are gone: a word that names no form any more is no error and opens the Board, the one form.
        for word in ["board", "list", "timeline", "grid"] {
            let dir = state_folder("overview_word");
            let path = dir.join("state.json");
            std::fs::write(&path, format!(r#"{{"server_id":9,"files":true,"overview":"{word}"}}"#)).unwrap();
            let state = State::load_from(&path);
            assert_eq!((state.server_id, state.files), (9, true), "{word}: the rest of the layout is read, not lost with a word nobody reads");
            state.save_to(&path).unwrap();
            let written = std::fs::read_to_string(&path).unwrap();
            // Mended for b1621 (it said that the next write leaves the word out): a key that this build has no field for is written back as it was,
            // for this build cannot tell a key that a build gave up (the overview) from one that a newer build wrote, and a person who goes back to the
            // build that reads it finds it. The word is still read as no form that is there.
            assert_eq!(serde_json::from_str::<serde_json::Value>(&written).unwrap()["overview"], word, "{word}: the word was not written back as it was: {written}");
            assert_eq!(serde_json::from_str::<State>(&written).unwrap().server_id, 9, "{written}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_state_file_keeps_its_mode_when_it_is_saved() {
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt as _;
        let dir = state_folder("mode");
        let path = dir.join("state.json");
        State::default().save_to(&path).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        State::default().save_to(&path).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(!dir.join("state.json.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_config_is_all_defaults() {
        let config = Config::parse("").unwrap();
        assert_eq!(config.theme, ThemeChoice::Auto);
        assert_eq!(config.font.family, "Menlo");
        assert_eq!(config.terminal.scrollback, 10_000);
        assert!(config.agents.is_empty());
    }

    #[test]
    fn a_config_is_read_and_clamped() {
        let config = Config::parse(
            r#"
            theme = "dark"
            [font]
            size = 500
            [terminal]
            scrollback = 5000000
            option_as_meta = false
            [[agents]]
            name = "Mine"
            command = "my-agent --flag"
            "#,
        )
        .unwrap();
        assert_eq!(config.theme, ThemeChoice::Dark);
        assert_eq!(config.font.size, 72.0);
        assert_eq!(config.terminal.scrollback, 100_000);
        assert!(!config.terminal.option_as_meta);
        assert_eq!(config.agents[0].command, "my-agent --flag");
    }

    #[test]
    fn the_font_of_an_empty_config_is_what_the_panes_have_always_had() {
        let font = Config::parse("").unwrap().font;
        assert_eq!(font, FontConfig::default());
        assert_eq!((font.family.as_str(), font.size, font.line_height), ("Menlo", 13.0, 1.0));
        assert_eq!((font.fallback, font.ligatures, font.weight), (None, None, FontWeight::Regular));
    }

    #[test]
    fn a_mac_with_sf_mono_and_no_saved_font_gets_sf_mono_one_without_gets_menlo_and_a_saved_font_is_kept() {
        let with: Vec<String> = ["Courier New", "Menlo", "Monaco", "SF Mono"].map(String::from).to_vec();
        let without: Vec<String> = ["Courier New", "Menlo", "Monaco"].map(String::from).to_vec();
        // The choice, as a function of what the file names and what the Mac has.
        assert_eq!(pane_family(None, &with), "SF Mono");
        assert_eq!(pane_family(None, &without), "Menlo");
        assert_eq!(pane_family(None, &[]), "Menlo", "a Mac whose fonts are not known is given the one every Mac has");
        assert_eq!(pane_family(Some("  "), &with), "SF Mono", "a name that is only blanks is no name");
        assert_eq!(pane_family(None, &["sf mono".to_string()]), "sf mono", "the family as the system writes it");
        for saved in ["Menlo", "Monaco", "Courier New", "JetBrains Mono"] {
            assert_eq!(pane_family(Some(saved), &with), saved, "{saved} is kept on a Mac that has SF Mono");
            assert_eq!(pane_family(Some(saved), &without), saved, "{saved} is kept on a Mac that has not");
        }
        // And as the window asks it, of a config that was read from text.
        let settled = |text: &str, installed: &[String]| {
            let mut config = Config::parse(text).unwrap();
            config.font.settle_for(installed);
            (config.font.family.clone(), config.font.family_named)
        };
        for (text, family, named) in [
            ("", "SF Mono", false),
            ("[font]\nsize = 14\n", "SF Mono", false),
            ("[font]\nfamily = \"\"\n", "SF Mono", false),
            ("[font]\nfamily = \"Menlo\"\n", "Menlo", true),
            ("[font]\nfamily = \"Monaco\"\n", "Monaco", true),
            ("[font]\nfamily = \"Courier New\"\n", "Courier New", true),
        ] {
            assert_eq!(settled(text, &with), (family.to_string(), named), "with SF Mono, {text:?}");
        }
        for (text, family) in [("", "Menlo"), ("[font]\nsize = 14\n", "Menlo"), ("[font]\nfamily = \"Menlo\"\n", "Menlo"), ("[font]\nfamily = \"Monaco\"\n", "Monaco")] {
            assert_eq!(settled(text, &without).0, family, "without SF Mono, {text:?}");
        }
        // Nobody asked: the config is what it always was, and the window is the one that settles it.
        assert_eq!(Config::default().font.family, "Menlo");
        assert!(!Config::default().font.family_named);
    }

    #[test]
    fn the_font_words_are_read_clamped_and_cleaned() {
        let font = |text: &str| Config::parse(&format!("[font]\n{text}")).unwrap().font;
        let set = font("line_height = 1.25\nligatures = true\nweight = \"Light\"\nfallback = [\" Symbols Nerd Font Mono \", \"symbols nerd font mono\", \"\", \"Apple Color Emoji\"]");
        assert_eq!((set.line_height, set.ligatures, set.weight), (1.25, Some(true), FontWeight::Light));
        assert_eq!(set.fallback, Some(vec!["Symbols Nerd Font Mono".to_string(), "Apple Color Emoji".to_string()]));
        // Out of range is held in it; a thing that is no number is the old line; a word that is no weight is regular.
        assert_eq!(font("line_height = 0.1").line_height, LINE_HEIGHTS.0);
        assert_eq!(font("line_height = 9").line_height, LINE_HEIGHTS.1);
        assert_eq!(font("line_height = nan").line_height, 1.0);
        assert_eq!(font("weight = \"bold\"").weight, FontWeight::Regular);
        assert_eq!(font("weight = \"MEDIUM\"").weight, FontWeight::Medium);
        // None at all is `[]`; left out is not said.
        assert_eq!(font("fallback = []").fallback, Some(Vec::new()));
        assert_eq!(font("size = 13").fallback, None);
        // Too many names keep the first of them.
        let many: Vec<String> = (0..40).map(|n| format!("\"F{n}\"")).collect();
        let kept = font(&format!("fallback = [{}]", many.join(", "))).fallback.unwrap();
        assert_eq!((kept.len(), kept[0].as_str()), (MOST_FALLBACKS, "F0"));
        // A word that is not a thing it knows is a mistake that is told, as for any other key.
        assert!(Config::parse("[font]\nligatures = \"yes\"").is_err());
    }

    #[test]
    fn the_tools_an_agent_is_given_are_what_is_chosen_and_say_how_they_are_started() {
        let words = |text: &str| Config::parse(text).unwrap().tools.set.options().words();
        assert_eq!(Config::default().tools.set, ToolsSet::Panes);
        assert!(words("").is_empty(), "the panes and the browser are what `cursio mcp` does with no word");
        assert_eq!(words("[tools]\nset = \"look\""), ["--read-only"]);
        assert_eq!(
            words("[tools]\nset = \"screen\""),
            ["--panes", "--browser", "--screen", "--project", "--publish", "--plugins"]
        );
        assert!(Config::parse("[tools]\nset = \"everything\"").is_err());
    }

    #[test]
    fn a_config_that_says_nothing_gives_a_thread_the_tools_of_the_tools_page() {
        assert_eq!((Config::default().chat_tools, Config::default().chat_tools()), (None, ChatTools::Panes));
        assert_eq!(Config::parse("").unwrap().chat_tools(), ChatTools::Panes);
        for (set_word, expected) in [("panes", ChatTools::Panes), ("look", ChatTools::Read), ("screen", ChatTools::All)] {
            let config = Config::parse(&format!("[tools]\nset = \"{set_word}\"")).unwrap();
            assert_eq!((config.chat_tools, config.chat_tools()), (None, expected), "{set_word}");
        }
    }

    #[test]
    fn a_thread_whose_config_says_none_has_none() {
        for body in [
            "chat_tools = \"none\"",
            "chat_tools = \"none\"\n[tools]\nset = \"panes\"",
            "chat_tools = \"none\"\n[tools]\nset = \"look\"",
            "chat_tools = \"none\"\n[tools]\nset = \"screen\"",
        ] {
            let config = Config::parse(body).unwrap();
            assert_eq!((config.chat_tools, config.chat_tools()), (Some(ChatTools::None), ChatTools::None), "{body}");
        }
    }

    #[test]
    fn the_switch_and_the_welcome_card_agree() {
        use crate::config_edit::{Pick, apply};
        for (body, expected_on, expected_level) in [
            ("", true, ChatTools::Panes),
            ("[tools]\nset = \"look\"", true, ChatTools::Read),
            ("[tools]\nset = \"screen\"", true, ChatTools::All),
            ("chat_tools = \"none\"", false, ChatTools::None),
            ("chat_tools = \"none\"\n[tools]\nset = \"screen\"", false, ChatTools::None),
            ("chat_tools = \"read\"\n[tools]\nset = \"panes\"", true, ChatTools::Read),
        ] {
            let config = Config::parse(body).unwrap();
            let settings_on = config.chat_tools() != ChatTools::None;
            let welcome_on = config.chat_tools() != ChatTools::None;
            assert_eq!((settings_on, welcome_on, config.chat_tools()), (expected_on, expected_on, expected_level), "{body}");
        }
        // Round-trip: fresh -> off -> on again.
        let off_text = apply(TEMPLATE, &Pick::ChatTools(ChatTools::None).changes()).unwrap();
        let off = Config::parse(&off_text).unwrap();
        assert_eq!((off.chat_tools, off.chat_tools()), (Some(ChatTools::None), ChatTools::None));
        let on_text = apply(&off_text, &Pick::ChatTools(ChatTools::of(off.tools.set)).changes()).unwrap();
        let on = Config::parse(&on_text).unwrap();
        assert_eq!((on.chat_tools, on.chat_tools()), (Some(ChatTools::Panes), ChatTools::Panes));
    }

    #[test]
    fn a_child_that_an_agent_starts_has_no_tools() {
        let fresh = Config::default();
        assert_eq!(fresh.chat_tools(), ChatTools::Panes);
        // A thread that the window starts for the user gets `--tools panes` added by `with_chat_tools`.
        let thread_cmd = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx -y @agentclientprotocol/claude-agent-acp";
        assert_eq!(
            crate::agents::with_chat_tools(thread_cmd, fresh.chat_tools()),
            "\"$CURSIO_BIN\" acp --name \"Claude Code\" --tools panes -- npx -y @agentclientprotocol/claude-agent-acp"
        );
        // What an agent starts for itself (`agent_start`) runs as given without `with_chat_tools`, and `cursio acp` without
        // `--tools` defaults to `ChatTools::None` (`serve() == None`), so a child never gets Cursio's tools unless explicitly given.
        assert_eq!(ChatTools::default(), ChatTools::None);
        assert_eq!(ChatTools::default().serve(), None);
        for child in ["claude", "codex", "omp", "sh -c 'echo child'"] {
            assert_eq!(crate::agents::with_chat_tools(child, fresh.chat_tools()), child, "{child}");
        }
    }

    #[test]
    fn the_tools_of_a_chat_follow_the_tools_page_until_a_level_is_said_and_each_level_is_a_way_to_start_the_server() {
        assert_eq!(ChatTools::default(), ChatTools::None, "the CLI still defaults to none");
        assert_eq!((Config::default().chat_tools, Config::default().chat_tools()), (None, ChatTools::Panes));
        for (word, level) in [("none", ChatTools::None), ("read", ChatTools::Read), ("panes", ChatTools::Panes), ("all", ChatTools::All)] {
            let config = Config::parse(&format!("chat_tools = \"{word}\"")).unwrap();
            assert_eq!((config.chat_tools, config.chat_tools()), (Some(level), level), "{word}");
            assert_eq!((ChatTools::parse(word), level.word()), (Some(level), word));
        }
        assert_eq!(ChatTools::parse(" ALL "), Some(ChatTools::All));
        assert_eq!(ChatTools::parse("everything"), None);
        assert!(Config::parse("chat_tools = \"everything\"").is_err());
        // The level that goes with what the page has chosen starts `cursio mcp` as an agent that is given the tools there has it.
        for set in [ToolsSet::Panes, ToolsSet::Look, ToolsSet::Screen] {
            let words: Vec<String> = ChatTools::of(set).serve().unwrap().iter().map(|word| word.to_string()).collect();
            assert_eq!(crate::mcp::Options::parse(&words).unwrap(), set.options(), "{set:?}");
        }
        // No tools is no server.
        assert_eq!(ChatTools::None.serve(), None);
    }

    #[test]
    fn a_program_may_write_to_the_clipboard_unless_the_config_says_off() {
        assert_eq!(Config::default().clipboard_osc52, ClipboardOsc52::Write);
        assert_eq!(Config::parse("").unwrap().clipboard_osc52, ClipboardOsc52::Write);
        assert_eq!(Config::parse("clipboard_osc52 = \"write\"").unwrap().clipboard_osc52, ClipboardOsc52::Write);
        assert_eq!(Config::parse("clipboard_osc52 = \"off\"").unwrap().clipboard_osc52, ClipboardOsc52::Off);
        // There is no word for letting it read.
        assert!(Config::parse("clipboard_osc52 = \"read\"").is_err());
        assert!(Config::parse("clipboard_osc52 = \"on\"").is_err());
    }

    #[test]
    fn the_key_that_goes_to_the_agent_that_waits_longest_is_none_until_one_is_given() {
        assert_eq!(Config::default().next_waiting, "");
        assert_eq!(Config::parse("").unwrap().next_waiting, "");
        assert_eq!(Config::parse("next_waiting = \"  ctrl-alt-n \"").unwrap().next_waiting, "ctrl-alt-n");
        assert!(Config::parse("next_waiting = 5").is_err());
        // The template says it, at its default, and what it says is read as that. Its line is read apart from the
        // rest: it comes after tables in the template, where a key would be one of the table's.
        let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# next_waiting")).map(|line| format!("{}\n", &line[2..])).collect();
        assert_eq!(Config::parse(&line).unwrap().next_waiting, "");
        assert_eq!(line.lines().count(), 1);
    }

    #[test]
    fn a_click_on_the_icon_opens_the_bar_unless_the_file_says_menu() {
        assert_eq!(Config::default().menubar_click, MenubarClick::Bar);
        assert_eq!(Config::parse("").unwrap().menubar_click, MenubarClick::Bar);
        for (word, choice) in [("bar", MenubarClick::Bar), ("menu", MenubarClick::Menu)] {
            assert_eq!(Config::parse(&format!("menubar_click = \"{word}\"")).unwrap().menubar_click, choice, "{word}");
        }
        assert!(Config::parse("menubar_click = \"both\"").is_err());
        assert!(Config::parse("menubar_click = true").is_err());
        // The template says it, at its default, in a line that is read apart from the tables before it.
        let line: String =
            TEMPLATE.lines().filter(|line| line.starts_with("# menubar_click")).map(|line| format!("{}\n", &line[2..])).collect();
        assert_eq!(line.lines().count(), 1, "the template says it once");
        assert_eq!(Config::parse(&line).unwrap().menubar_click, MenubarClick::Bar);
    }

    #[test]
    fn the_quick_entry_key_is_ctrl_alt_q_until_the_file_says_another_or_none() {
        // Mended to the NEW fact (b1929): on Windows no key is set until the Shortcuts page's switch says so (`Pick::PcKeys`), so the key a file that says nothing has is none there.
        let at_start = if cfg!(windows) { "" } else { "ctrl-alt-q" };
        assert_eq!(Config::default().quick_entry.key, at_start);
        assert_eq!(Config::parse("").unwrap().quick_entry.key, at_start);
        assert_eq!(Config::parse("[quick_entry]\nkey = \"cmd-shift-space\"").unwrap().quick_entry.key, "cmd-shift-space");
        // Empty is no key, which is how it is turned off.
        assert_eq!(Config::parse("[quick_entry]\nkey = \"\"").unwrap().quick_entry.key, "");
        assert!(Config::parse("[quick_entry]\nkey = 5").is_err());
        // The template says it, in its table, at its default.
        let config = Config::parse(TEMPLATE).unwrap();
        assert_eq!(config.quick_entry, Config::default().quick_entry);
        assert!(TEMPLATE.lines().any(|line| line == "# [quick_entry]"), "the template has the table");
    }

    /// The hotkey reader is the window's, so this check is not made where there is no window (the session server on a far computer).
    #[cfg(feature = "gui")]
    #[test]
    fn the_quick_entry_key_is_one_the_hotkey_reader_knows_and_no_other_shortcut_has_it() {
        // Mended to the NEW fact (b1929): the keys of the window, the agents and the bar are none at the start on Windows, so what is read here is the keys that the switch of the
        // Shortcuts page sets (`SHOW_KEY`, `ANSWER_KEY`, `QUICK_KEY`), which are the defaults of every other system.
        let defaults = Config::default();
        let key = crate::hotkey::parse(QUICK_KEY).unwrap();
        for other in [SHOW_KEY, defaults.voice.key.as_str(), ANSWER_KEY, defaults.region.key.as_str()] {
            assert_ne!(crate::hotkey::parse(other).unwrap(), key, "{other}");
        }
    }

    #[test]
    fn the_dock_carries_the_count_of_asks_unless_the_file_says_it_does_not() {
        assert!(Config::default().dock_badge());
        assert!(Config::parse("").unwrap().dock_badge());
        assert!(!Config::parse("dock_badge = false").unwrap().dock_badge());
        assert!(Config::parse("dock_badge = true").unwrap().dock_badge());
        assert!(Config::parse("dock_badge = 3").is_err());
        // The template says it, at its default, in a line that is read apart from the tables before it. Mended to the NEW fact (build105,
        // t3): `dock_badge_counts` is a second key that starts with these words, so the filter names the key and its ` =`; that key's own
        // line is pinned in `notify::dock_count_tests`.
        let line: String =
            TEMPLATE.lines().filter(|line| line.starts_with("# dock_badge =")).map(|line| format!("{}\n", &line[2..])).collect();
        assert_eq!(line.lines().count(), 1);
        assert!(Config::parse(&line).unwrap().dock_badge());
    }

    #[test]
    fn a_thread_shows_what_the_agent_thought_unless_the_file_says_it_does_not() {
        assert!(Config::default().show_thoughts());
        assert_eq!(Config::default().show_thoughts, None, "a default is not written out");
        assert!(Config::parse("").unwrap().show_thoughts());
        assert!(!Config::parse("show_thoughts = false").unwrap().show_thoughts());
        assert!(Config::parse("show_thoughts = true").unwrap().show_thoughts());
        assert!(Config::parse("show_thoughts = \"no\"").is_err());
        // The template says it, at its default, in a line that is read apart from the tables before it.
        let line: String =
            TEMPLATE.lines().filter(|line| line.starts_with("# show_thoughts")).map(|line| format!("{}\n", &line[2..])).collect();
        assert_eq!(line.lines().count(), 1);
        assert!(Config::parse(&line).unwrap().show_thoughts());
    }

    #[test]
    fn the_key_of_the_prototype_viewer_that_is_gone_is_still_read_and_the_template_no_longer_offers_it() {
        assert!(Config::parse("diff_kit = true").unwrap().diff_kit, "a file that still has the key keeps parsing");
        assert!(Config::parse("diff_kit = \"no\"").is_err(), "and a word that is not a switch is still a mistake");
        assert!(!TEMPLATE.lines().any(|line| line.contains("diff_kit")), "the template says nothing of it");
    }

    #[test]
    fn the_key_of_the_switch_that_is_gone_is_still_read_and_the_template_no_longer_offers_it() {
        assert_eq!(Config::parse("new_page = false").unwrap().new_page, Some(false), "a file that still has the key keeps parsing");
        assert!(Config::parse("new_page = \"no\"").is_err(), "and a word that is not a switch is still a mistake");
        assert!(!TEMPLATE.lines().any(|line| line.contains("new_page")), "the template says nothing of it");
    }

    #[test]
    fn the_rail_is_on_every_space_unless_the_file_says_it_is_not() {
        assert!(Config::default().rail_everywhere());
        assert!(Config::parse("").unwrap().rail_everywhere());
        assert!(!Config::parse("rail_everywhere = false").unwrap().rail_everywhere());
        assert!(Config::parse("rail_everywhere = true").unwrap().rail_everywhere());
        assert!(Config::parse("rail_everywhere = \"no\"").is_err());
        // The template says it, at its default. Its line is read apart from the rest: it comes after tables in the
        // template, where a key would be one of the table's.
        let line: String =
            TEMPLATE.lines().filter(|line| line.starts_with("# rail_everywhere")).map(|line| format!("{}\n", &line[2..])).collect();
        assert_eq!(line.lines().count(), 1);
        assert!(Config::parse(&line).unwrap().rail_everywhere());
    }

    #[test]
    fn an_agent_may_not_bring_a_tab_to_the_front_unless_the_person_says_so() {
        assert!(!Config::default().agents_may_focus);
        assert!(!Config::parse("").unwrap().agents_may_focus);
        assert!(Config::parse("agents_may_focus = true").unwrap().agents_may_focus);
        assert!(!Config::parse("agents_may_focus = false").unwrap().agents_may_focus);
        assert!(Config::parse("agents_may_focus = \"yes\"").is_err());
        // The key sits beside `[[agents]]`, the person's own agents, which stay what they were.
        let both = Config::parse("agents_may_focus = true\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n").unwrap();
        assert!(both.agents_may_focus);
        assert_eq!(both.agents.len(), 1);
        // The template says it, at its default, among the keys before its first table, where a line that is uncommented is a key of
        // the file and not of a table.
        let line: String =
            TEMPLATE.lines().filter(|line| line.starts_with("# agents_may_focus")).map(|line| format!("{}\n", &line[2..])).collect();
        assert_eq!(line.lines().count(), 1);
        assert!(!Config::parse(&line).unwrap().agents_may_focus);
        let first_table = TEMPLATE.lines().position(|line| line.starts_with("# [")).unwrap();
        assert!(TEMPLATE.lines().position(|line| line.starts_with("# agents_may_focus")).unwrap() < first_table);
    }

    #[test]
    fn a_tab_comes_to_the_front_only_when_it_was_asked_for_and_the_person_allowed_it() {
        assert_eq!(focus_for(true, true), Focus::Go);
        // The switch is off: the person is asked, and the tab stays where it is.
        assert_eq!(focus_for(false, true), Focus::Ask);
        // Nobody asked for it to come forward: it stays, whatever the switch says.
        assert_eq!(focus_for(true, false), Focus::Ask);
        assert_eq!(focus_for(false, false), Focus::Ask);
    }

    #[test]
    fn the_template_is_a_valid_config_that_changes_nothing() {
        let config = Config::parse(TEMPLATE).unwrap();
        let defaults = Config::default();
        assert_eq!(config.theme, defaults.theme);
        assert_eq!(config.font.size, defaults.font.size);
        assert!(config.agents.is_empty());
        // Every setting it mentions is one the parser knows.
        let uncommented: String = TEMPLATE
            .lines()
            .filter_map(|line| line.strip_prefix("# "))
            .filter(|line| {
                line.starts_with('[')
                    || line.contains(" = ")
                    || line.starts_with("name")
                    || line.starts_with("command")
            })
            .collect::<Vec<_>>()
            .join("\n");
        let config = Config::parse(&uncommented).unwrap();
        assert_eq!(config.agents.len(), 2);
        assert_eq!(config.agents[1].command, "cursio acp --approve read -- gemini --experimental-acp");
        assert_eq!(config.builtin_agents, Some(true));
        assert_eq!(config.window.width, 1180.0);
        // What it says about the key, the notifications and the machine is
        // what the defaults are (but for the example machine).
        assert_eq!(config.hotkey.key, defaults.hotkey.key);
        assert_eq!(config.hotkey.style, SummonStyle::Window);
        assert_eq!(config.hotkey.hide_on_blur, Some(false));
        assert!(config.menubar.icon);
        assert_eq!(config.notifications.finished_after, defaults.notifications.finished_after);
        assert_eq!(config.notifications.agent_idle, defaults.notifications.agent_idle);
        // And the dictation.
        assert!(config.voice.enabled);
        assert_eq!(config.voice.key, defaults.voice.key);
        assert_eq!(config.voice.mode, defaults.voice.mode);
        assert_eq!(config.voice.language, defaults.voice.language);
        assert_eq!(config.voice.send, defaults.voice.send);
        assert_eq!(config.voice.on_device, defaults.voice.on_device);
        // And pointing at the screen.
        assert_eq!(config.region, defaults.region);
        // And the tools of Cursio that an agent is given.
        assert_eq!(config.tools, defaults.tools);
        assert_eq!((config.chat_tools, config.chat_tools()), (defaults.chat_tools, defaults.chat_tools()));
        assert_eq!(config.clipboard_osc52, defaults.clipboard_osc52);
        let chat_tools: String =
            TEMPLATE.lines().filter_map(|line| line.strip_prefix("# chat_tools")).map(|rest| format!("chat_tools{rest}\n")).collect();
        let own_tools = Config::parse(&chat_tools).unwrap();
        assert_eq!((own_tools.chat_tools, own_tools.chat_tools()), (Some(ChatTools::Panes), ChatTools::Panes));
        // And the checkpoints, which a chat keeps unless the config says no (an agent in a terminal, when it says yes), at the limits
        // that are the defaults. Their lines are read apart from the rest: they come after tables in the template, where a key would be
        // one of the table's.
        let checkpoints: String =
            TEMPLATE.lines().filter_map(|line| line.strip_prefix("# checkpoints")).map(|rest| format!("checkpoints{rest}\n")).collect();
        let own = Config::parse(&checkpoints).unwrap();
        assert_eq!((own.checkpoints, defaults.checkpoints), (Some(true), None));
        assert!(defaults.checkpoints_in_chats() && !defaults.checkpoints_in_hooks());
        assert!(own.checkpoints_in_chats() && own.checkpoints_in_hooks());
        let off = Config::parse("checkpoints = false").unwrap();
        assert!(!off.checkpoints_in_chats() && !off.checkpoints_in_hooks(), "false is neither");
        assert_eq!((own.checkpoints_max_files, own.checkpoints_max_mib), (Some(50_000), Some(2048)));
        assert_eq!(config.forwards.len(), 1);
        assert_eq!((config.forwards[0].machine.as_str(), config.forwards[0].local, config.forwards[0].remote), ("devbox", 3000, 3000));
        assert_eq!(config.forwards[0].name, "devbox:3000");
        assert_eq!(config.machines.len(), 1);
        assert_eq!(config.machines[0].name, "devbox");
        assert_eq!(config.machines[0].ssh_args, ["-p", "2222"]);
        // And the example schedule starts an agent in a project.
        assert!(config.schedules.problems.is_empty(), "{:?}", config.schedules.problems);
        assert_eq!(config.schedules.list.len(), 1);
        assert_eq!(config.schedules.list[0].agent_name(), Some("claude"));
        assert_eq!(config.schedules.list[0].project_dir(), Some("~/Projects/app"));
        assert_eq!(config.schedules.list[0].max_minutes, 90);
    }

    #[test]
    fn the_key_and_the_notifications_are_on_unless_told_otherwise() {
        let config = Config::parse("").unwrap();
        // Mended to the NEW fact (b1929): the key that shows Cursio from any program is on from the start everywhere but on Windows, where a switch on the Shortcuts page turns it on.
        assert_eq!(config.hotkey.enabled, !cfg!(windows));
        assert_eq!(config.hotkey.style, SummonStyle::Window);
        assert!(config.menubar.icon);
        assert!(config.notifications.enabled);
        assert!(config.machines.is_empty());

        let config = Config::parse(
            r#"
            [hotkey]
            enabled = false
            style = "dropdown"
            height = 7
            [menubar]
            icon = false
            [notifications]
            finished_after = 0
            agent_idle = 30
            "#,
        )
        .unwrap();
        assert!(!config.hotkey.enabled);
        assert_eq!(config.hotkey.style, SummonStyle::Dropdown);
        // The panel is never taller than the screen, nor a sliver.
        assert_eq!(config.hotkey.height, 1.0);
        assert!(!config.menubar.icon);
        assert_eq!(config.notifications.finished_after, 0);
        assert_eq!(config.notifications.agent_idle, 30);
        assert!(config.notifications.bell);
    }

    #[test]
    fn the_buttons_on_banners_are_on_unless_the_file_turns_them_off_and_the_rest_of_the_table_is_what_it_was() {
        assert!(Config::parse("").unwrap().notifications.banner_buttons);
        assert!(Config::parse("[notifications]\nbell = false\n").unwrap().notifications.banner_buttons);
        let config = Config::parse("[notifications]\nbanner_buttons = false\n").unwrap();
        assert!(!config.notifications.banner_buttons);
        // Turning them off touches nothing else of the table.
        assert_eq!(config.notifications, NotificationConfig { banner_buttons: false, ..NotificationConfig::default() });
        // The sample file says the key, and says it as it stands: on.
        assert!(TEMPLATE.contains("# banner_buttons = true"));
        let sample = TEMPLATE.replace("# [notifications]", "[notifications]").replace("# banner_buttons = true", "banner_buttons = true");
        assert!(Config::parse(&sample).unwrap().notifications.banner_buttons);
    }

    #[test]
    fn the_end_of_a_limit_is_told_unless_the_file_turns_it_off_and_it_is_a_switch_of_its_own() {
        assert!(Config::parse("").unwrap().notifications.limit_reset);
        assert!(Config::parse("[notifications]\nbell = false\n").unwrap().notifications.limit_reset);
        let config = Config::parse("[notifications]\nlimit_reset = false\n").unwrap();
        assert!(!config.notifications.limit_reset);
        // It does not take the buttons of the other banners with it, and touches nothing else of the table.
        assert!(config.notifications.banner_buttons);
        assert_eq!(config.notifications, NotificationConfig { limit_reset: false, ..NotificationConfig::default() });
        let config = Config::parse("[notifications]\nbanner_buttons = false\n").unwrap();
        assert!(config.notifications.limit_reset);
        // The sample file says the key, and says it as it stands: on.
        assert!(TEMPLATE.contains("# limit_reset = true"));
        let sample = TEMPLATE.replace("# [notifications]", "[notifications]").replace("# limit_reset = true", "limit_reset = true");
        assert!(Config::parse(&sample).unwrap().notifications.limit_reset);
    }

    #[test]
    fn the_threads_that_wait_for_a_limit_are_kept_in_the_layout_and_an_older_layout_has_none() {
        // Nothing waited for, nothing written: a layout of a person who never meets a limit is as it was.
        let none = serde_json::to_string(&State::default()).unwrap();
        assert!(!none.contains("limit_waits"), "{none}");
        let kept = State {
            limit_waits: vec![
                LimitWait { thread: "s-1".into(), name: "Fix the build".into(), resets_at: 1_790_000_000, row: Some(14) },
                LimitWait { thread: "s-2".into(), name: "Claude".into(), resets_at: 1_790_003_600, row: None },
            ],
            ..State::default()
        };
        let text = serde_json::to_string(&kept).unwrap();
        let back: State = serde_json::from_str(&text).unwrap();
        // What comes back is the id, the name and the time; the row of this run's Thread is not a fact of the file.
        assert_eq!(back.limit_waits.len(), 2);
        assert_eq!(back.limit_waits[0], LimitWait { thread: "s-1".into(), name: "Fix the build".into(), resets_at: 1_790_000_000, row: None });
        assert_eq!(back.limit_waits[1].thread, "s-2");
        assert!(!text.contains("\"row\""), "{text}");
        // A layout written before the key was there reads as none, and a word of it the file has that this build does not know is let go.
        let older: State = serde_json::from_str(r#"{"active":1,"tabs":[]}"#).unwrap();
        assert!(older.limit_waits.is_empty());
        let odd: State = serde_json::from_str(r#"{"limit_waits":[{"thread":"s-9","resets_at":5,"colour":"red"}]}"#).unwrap();
        assert_eq!(odd.limit_waits, vec![LimitWait { thread: "s-9".into(), name: String::new(), resets_at: 5, row: None }]);
    }

    #[test]
    fn dictation_is_on_and_held_by_default_and_can_be_told_otherwise() {
        let config = Config::parse("").unwrap();
        assert!(config.voice.enabled);
        assert_eq!(config.voice.key, "ctrl-alt-v");
        assert_eq!(config.voice.mode, VoiceMode::Hold);
        assert!(config.voice.language.is_empty());
        // Words are typed, not run, unless it is asked for.
        assert!(!config.voice.send);
        assert!(config.voice.on_device);

        let config = Config::parse(
            r#"
            [voice]
            enabled = false
            key = "f5"
            mode = "toggle"
            language = "ru-RU"
            send = true
            on_device = false
            "#,
        )
        .unwrap();
        assert!(!config.voice.enabled);
        assert_eq!(config.voice.key, "f5");
        assert_eq!(config.voice.mode, VoiceMode::Toggle);
        assert_eq!(config.voice.language, "ru-RU");
        assert!(config.voice.send);
        assert!(!config.voice.on_device);
        assert!(Config::parse("[voice]\nmode = \"shout\"").is_err());
    }

    #[test]
    fn old_rig_tables_are_ignored_and_a_schedule_that_starts_a_rig_is_told_and_does_not_break_the_config() {
        let config = Config::parse(
            r#"
            [[rig]]
            name = "review"
            cwd = "~/app"
              [[rig.seat]]
              name = "builder"
              run = "claude"
              prompt = "Do it."
              worktree = true
            [[schedule]]
            name = "nightly"
            when = "daily 09:00"
            rig = "review"
            [[schedule]]
            name = "tests"
            when = "every 30m"
            command = "cargo test"
            "#,
        )
        .unwrap();
        assert_eq!(config.legacy_rig_tables, 1);
        assert_eq!(config.schedules.list.len(), 1);
        assert_eq!(config.schedules.list[0].name, "tests");
        assert_eq!(
            config.schedules.problems,
            ["schedule \"nightly\": this rule starts a rig, and rigs are gone: choose an agent or a command"]
        );
    }

    #[test]
    fn the_folder_of_tasks_may_be_left_out_and_is_never_only_blanks() {
        assert_eq!(Config::default().editor, None);
        assert_eq!(Config::parse("editor = \"  Zed \"").unwrap().editor.as_deref(), Some("Zed"));
        assert_eq!(Config::parse("editor = \" \"").unwrap().editor, None);
        // The three words are kept as written; another word is an app or a program, as it was before the doors to the editor.
        for word in ["cursor", "zed", "vscode", "Sublime Text", "nvim"] {
            assert_eq!(Config::parse(&format!("editor = \"{word}\"")).unwrap().editor.as_deref(), Some(word));
        }
        assert_eq!(Config::default().worktree_dir, None);
        assert_eq!(Config::parse("").unwrap().worktree_dir, None);
        assert_eq!(Config::parse("worktree_dir = \"  ~/tasks \"").unwrap().worktree_dir.as_deref(), Some("~/tasks"));
        assert_eq!(Config::parse("worktree_dir = \"   \"").unwrap().worktree_dir, None);
        assert_eq!(Config::default().worktree_cow, cfg!(target_os = "macos"));
        assert_eq!(Config::parse("").unwrap().worktree_cow, cfg!(target_os = "macos"));
        assert!(!Config::parse("worktree_cow = false").unwrap().worktree_cow);
        assert!(Config::parse("worktree_cow = true").unwrap().worktree_cow);
    }

    #[test]
    fn a_merged_tasks_worktree_is_cleaned_by_itself_only_when_the_file_says_how_many_days_and_never_for_ever() {
        assert_eq!(Config::default().worktree_clean_days, 0, "off");
        assert_eq!(Config::parse("").unwrap().worktree_clean_days, 0);
        assert_eq!(Config::parse("worktree_clean_days = 7").unwrap().worktree_clean_days, 7);
        assert_eq!(Config::parse("worktree_clean_days = 0").unwrap().worktree_clean_days, 0);
        // A typing mistake is a year at the most, and a word or a negative number is a fault of the file that is told, never a clean-up.
        assert_eq!(Config::parse("worktree_clean_days = 70000").unwrap().worktree_clean_days, MOST_CLEAN_DAYS);
        assert!(Config::parse("worktree_clean_days = -3").is_err());
        assert!(Config::parse("worktree_clean_days = \"soon\"").is_err());
        assert!(Config::parse("worktree_clean_days = true").is_err());
        assert_eq!(CLEAN_DAYS_ON, 7, "a week is what the switch asks for");
    }

    #[test]
    fn schedules_are_read_one_at_a_time_and_a_wrong_one_is_told_and_the_others_kept() {
        let config = Config::parse(
            r#"
            [[machine]]
            name = "devbox"
            host = "me@devbox"
            [[rig]]
            name = "review"
            [[schedule]]
            name = "nightly"
            when = "weekdays 02:00"
            tz = "Europe/Moscow"
            agent = "claude"
            prompt = "Look at yesterday."
            on_overlap = "queue"
            max_minutes = 90
            machine = "devbox"
            [[schedule]]
            name = "tests"
            when = "every 30m"
            command = "cargo test"
            project = "~/app"
            max_minutes = 99999
            [[schedule]]
            name = "agent"
            when = "daily 09:00"
            agent = "claude"
            prompt = "Hello."
            enabled = false
            [[schedule]]
            name = "bad when"
            when = "sometimes"
            agent = "claude"
            [[schedule]]
            name = "had rig"
            when = "daily 09:00"
            rig = "review"
            [[schedule]]
            name = "typo"
            when = "daily 09:00"
            agent = "claude"
            enable = false
            [[schedule]]
            name = "nightly"
            when = "daily 10:00"
            agent = "claude"
            [[schedule]]
            when = "daily 09:00"
            [[schedule]]
            name = "wrong type"
            when = "daily 09:00"
            agent = "claude"
            max_minutes = "ten"
            [[schedule]]
            name = "both"
            when = "daily 09:00"
            agent = "claude"
            command = "cargo test"
            [[schedule]]
            name = "nothing"
            when = "daily 09:00"
            [[schedule]]
            name = "far"
            when = "daily 09:00"
            agent = "claude"
            machine = "elsewhere"
            [[schedule]]
            name = "a-name-that-is-much-too-long-for-a-pane"
            when = "daily 09:00"
            agent = "claude"
            "#,
        )
        .unwrap();
        let names: Vec<&str> = config.schedules.list.iter().map(|schedule| schedule.name.as_str()).collect();
        assert_eq!(names, ["nightly", "tests", "agent"]);
        let nightly = &config.schedules.list[0];
        assert_eq!(nightly.on_overlap, Overlap::Queue);
        assert_eq!((nightly.max_minutes, nightly.agent_name(), nightly.machine_name()), (90, Some("claude"), Some("devbox")));
        assert_eq!(config.schedules.list[1].max_minutes, 10_080, "a week at most");
        assert_eq!(config.schedules.list[1].on_overlap, Overlap::Skip, "skipped unless it says queue");
        assert!(config.schedules.list[0].enabled && !config.schedules.list[2].enabled);
        let problems = config.schedules.problems.join("\n");
        for says in [
            "\"bad when\": when = \"sometimes\": column 1",
            "\"had rig\": this rule starts a rig, and rigs are gone: choose an agent or a command",
            "\"typo\": unknown field `enable`",
            "schedule \"nightly\": is a second schedule",
            "schedule number 8: missing field `name`",
            "\"wrong type\"",
            "\"both\": says a command and an agent",
            "\"nothing\": starts nothing",
            "\"far\": no machine is called elsewhere",
            "more than 20 characters",
        ] {
            assert!(problems.contains(says), "{says}\n{problems}");
        }
        assert_eq!(config.schedules.problems.len(), 10, "{problems}");
        // Not a list of tables: said, and the file is still read.
        let config = Config::parse("schedule = 5\n[font]\nsize = 20").unwrap();
        assert!(config.schedules.list.is_empty() && config.schedules.problems.len() == 1);
        assert_eq!(config.font.size, 20.0);
        assert!(Config::parse("").unwrap().schedules.problems.is_empty());
    }

    #[test]
    fn the_words_of_the_asks_are_read_from_prompts_and_a_key_that_is_not_one_is_told_once_with_the_rest_still_held() {
        let none = Config::parse("").unwrap().prompts;
        assert_eq!(none, PromptsConfig::default());
        assert!(PromptsConfig::KEYS.iter().all(|key| none.get(key).is_none()) && none.problems.is_empty());

        let config = Config::parse(
            r#"
            [font]
            size = 20
            [prompts]
            git_commit = "  Commit {branch} in small steps.  "
            git_commit_push = "Commit and push {branch}."
            git_pull_request = "Open it against {base}."
            git_review = "Review {branch} against {base}."
            git_fix_comments = "Fix the comments on {pull}."
            git_conflicts = "Settle the conflicts with {base}."
            git_comit = "a typo"
            git_review_all = "another"
            "#,
        )
        .unwrap();
        let prompts = &config.prompts;
        assert_eq!(prompts.get("git_commit"), Some("Commit {branch} in small steps."), "trimmed");
        assert_eq!(prompts.get("git_commit_push"), Some("Commit and push {branch}."));
        assert_eq!(prompts.get("git_pull_request"), Some("Open it against {base}."));
        assert_eq!(prompts.get("git_review"), Some("Review {branch} against {base}."));
        assert_eq!(prompts.get("git_fix_comments"), Some("Fix the comments on {pull}."));
        assert_eq!(prompts.get("git_conflicts"), Some("Settle the conflicts with {base}."));
        assert_eq!(prompts.get("git_nothing"), None);
        assert_eq!(prompts.problems.len(), 2, "{:?}", prompts.problems);
        assert!(prompts.problems.iter().any(|line| line.starts_with("prompts.git_comit is not a key of [prompts]") && line.contains("git_commit_push")));
        assert!(prompts.problems.iter().any(|line| line.starts_with("prompts.git_review_all is not a key")));
        assert_eq!(config.font.size, 20.0, "the rest of the file is read as it was written");

        // A value that is not text, or is empty, is told, and the sentence Cursio has stays.
        let config = Config::parse("[prompts]\ngit_commit = 5\ngit_review = \"  \"\ngit_conflicts = \"Fix {base}.\"").unwrap();
        assert_eq!((config.prompts.get("git_commit"), config.prompts.get("git_review")), (None, None));
        assert_eq!(config.prompts.get("git_conflicts"), Some("Fix {base}."));
        assert_eq!(config.prompts.problems.len(), 2, "{:?}", config.prompts.problems);
        assert!(config.prompts.problems[0].starts_with("prompts.git_commit is not text"), "{:?}", config.prompts.problems);
        assert!(config.prompts.problems[1].starts_with("prompts.git_review is empty"), "{:?}", config.prompts.problems);
        // Not a table: said, and the file is still read.
        let config = Config::parse("prompts = 5\n[font]\nsize = 18").unwrap();
        assert_eq!(config.prompts.problems, ["`prompts` is not a [prompts] table"]);
        assert_eq!(config.font.size, 18.0);
        // What the template shows is read, and is nothing wrong.
        let shown = TEMPLATE.lines().filter_map(|line| line.strip_prefix("# ")).filter(|line| *line == "[prompts]" || (line.starts_with("git_") && line.contains(" = ")));
        let shown = Config::parse(&shown.collect::<Vec<_>>().join("\n")).unwrap();
        assert!(shown.prompts.problems.is_empty() && shown.prompts.get("git_commit").is_some() && shown.prompts.get("git_review").is_some(), "{:?}", shown.prompts);
    }

    #[test]
    fn machines_need_a_name_and_a_host_and_a_name_only_once() {
        let config = Config::parse(
            r#"
            [[machine]]
            name = "devbox"
            host = "me@devbox"
            command = "~/bin/cursio"
            [[machine]]
            name = "devbox"
            host = "someone@else"
            [[machine]]
            name = ""
            host = "nowhere"
            [[machine]]
            name = "no host"
            host = "  "
            [[machine]]
            name = "build"
            host = "build.internal"
            ssh_args = ["-p", "2222", "-J", "jump"]
            "#,
        )
        .unwrap();
        let names: Vec<&str> = config.machines.iter().map(|machine| machine.name.as_str()).collect();
        assert_eq!(names, ["devbox", "build"]);
        assert_eq!(config.machines[0].host, "me@devbox");
        assert_eq!(config.machines[0].command.as_deref(), Some("~/bin/cursio"));
        assert_eq!(config.machines[1].ssh_args.len(), 4);
        // Not watched unless it says so.
        assert!(config.machines.iter().all(|machine| !machine.watch));
        let watched = Config::parse("[[machine]]\nname = \"w\"\nhost = \"me@w\"\nwatch = true\n").unwrap();
        assert!(watched.machines[0].watch);
        // A machine without a host is a mistake worth hearing about.
        assert!(Config::parse("[[machine]]\nname = \"x\"").is_err());
    }

    #[test]
    fn every_machine_keeps_its_layout_in_a_file_of_its_own() {
        let local = state_path_for(None);
        let a = state_path_for(Some("dev box"));
        let b = state_path_for(Some("dev_box"));
        assert_eq!(local.file_name().unwrap(), "state.json");
        assert_ne!(a, b, "names that differ only in a character that is replaced");
        assert_ne!(a, local);
        for path in [&a, &b] {
            let name = path.file_name().unwrap().to_string_lossy();
            assert!(name.starts_with("state-dev_box-") && name.ends_with(".json"), "{name}");
            assert!(!name.contains('/') && !name.contains(' '));
        }
        // A name cannot walk out of the folder.
        let sneaky = state_path_for(Some("../../etc/passwd"));
        assert_eq!(sneaky.parent(), local.parent());
    }

    #[test]
    fn a_broken_config_says_where() {
        assert!(Config::parse("theme = 3").is_err());
    }

    #[test]
    fn a_config_file_with_a_mistake_on_line_three_says_the_path_the_line_and_the_column_in_one_line() {
        let dir = std::env::temp_dir().join(format!("cursio-config-load-mistake-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        // The mistake is the value on the third line: a number where the name of a look is.
        let text = "tabs = \"vertical\"\n\ntheme = 3\n";
        std::fs::write(&path, text).unwrap();
        let (config, problem) = Config::load_from(&path);
        let problem = problem.expect("a file with a mistake in it is told of");
        // Mended to the new fact (`fix150`, b460): what is used is the file without the wrong value, where it was the defaults, the good
        // key beside the mistake with them.
        assert_eq!(config, Config::parse("tabs = \"vertical\"\n").unwrap(), "what is used is the file without the wrong value");
        // As the files of a project say it (`Config::mistake_in`): where, then what, and it is one line; the key is named after the place.
        let at = Config::mistake_in(text, &Config::parse(text).unwrap_err());
        assert!(at.starts_with("line 3, column "), "{at}");
        let said = at.replacen(": ", ": theme is left out, ", 1);
        assert_eq!(problem, format!("{}: {said}; {REST_IS_USED}", path.display()));
        assert!(!problem.contains('\n'), "one line: {problem:?}");
        // A file that is fine, and one that is not there, are told of by nothing.
        std::fs::write(&path, "tabs = \"vertical\"\n").unwrap();
        assert_eq!(Config::load_from(&path).1, None);
        assert_eq!(Config::load_from(&dir.join("no-such-file.toml")).1, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_scheme_is_named_by_the_theme_key() {
        let theme = |text: &str| Config::parse(text).unwrap().theme;
        assert_eq!(theme(""), ThemeChoice::Auto);
        assert_eq!(theme("theme = \"auto\""), ThemeChoice::Auto);
        assert_eq!(theme("theme = \"dark\""), ThemeChoice::Dark);
        assert_eq!(theme("theme = \"light\""), ThemeChoice::Light);
        assert_eq!(theme("theme = \"nord\""), ThemeChoice::Scheme("nord"));
        assert_eq!(theme("theme = \"Tokyo-Night\""), ThemeChoice::Scheme("tokyo-night"));
        // The name of a scheme Cursio does not have is the same as no name: the default, with nothing said against it.
        assert_eq!(theme("theme = \"no-such-scheme\""), ThemeChoice::Auto);
        assert_eq!(theme("theme = \"cursio-dark\""), ThemeChoice::Dark);
    }

    #[test]
    fn every_id_comes_back_as_itself_from_the_word_that_is_written_for_it() {
        for id in SCHEME_IDS {
            let choice = ThemeChoice::from_word(id);
            assert_ne!(choice, ThemeChoice::Auto, "{id} is not known");
            assert_eq!(ThemeChoice::from_word(choice.word()), choice, "{id}");
            assert_eq!(choice.word(), id, "{id}");
        }
    }

    // MENDED to the new fact (A979c, his «стиль интерфейса по умолчанию глас»): "the glass is off unless the file asks for it" was said of every window; a person's own window has it on until the
    // file says otherwise (`InterfaceStyle::UNTIL_SAID`, pinned in `config::default_look_tests`). The half that stays is the window of a script and of a unit test, held under
    // `OwnWindow::scripted()` so that it does not depend on how the process was started, and a file that says `glass = false` keeps the solid look in a person's own window.
    #[test]
    fn the_glass_is_off_in_a_window_that_a_script_drives_unless_the_file_asks_for_it() {
        let _script = OwnWindow::scripted();
        assert!(!Config::parse("").unwrap().glass);
        assert!(!Config::default().glass);
        assert!(Config::parse("glass = true").unwrap().glass);
        assert!(Config::parse("glass = 1").is_err());
        let _own = OwnWindow::now();
        assert!(!Config::parse("glass = false").unwrap().glass, "a person who turned it off keeps it off");
    }

    #[test]
    fn the_layout_survives_a_round_trip() {
        let state = State {
            version: 0,
            restoring: 0,
            server_id: 7,
            active: 1,
            tabs: vec![TabState {
                root: NodeState::Split {
                    axis: AxisState::Columns,
                    ratio: 0.4,
                    first: Box::new(NodeState::Leaf {
                        pane: 1,
                        cwd: Some("/tmp".into()),
                    }),
                    second: Box::new(NodeState::Leaf { pane: 2, cwd: None }),
                },
                focused: 2,
                name: Some("build".into()),
                kept_with: Some("/Users/me/code/app".into()),
                pinned: true,
                marks: [(1, "coral:rocket".to_string()), (2, "sky".to_string())].into(),
                zoomed: Some(2),
                managers: vec![2],
                agents: std::collections::BTreeMap::new(),
                floats: Vec::new(),
                panel: None,
            }],
            appearance: Some("dark".into()),
            font_size: Some(15.0),
            window: Some(WindowState {
                x: 120.0,
                y: 80.0,
                width: 1000.0,
                height: 700.0,
                maximized: true,
            }),
            machines: vec!["devbox".into(), "build".into()],
            machine: Some("build".into()),
            style: Some(SummonStyle::Dropdown),
            fullscreen: Some(true),
            rail_side: Some(RailSide::Left),
            rail_at: Some(0.25),
            rail_sort: Some("order".into()),
            files: true,
            files_width: Some(310.0),
            files_ratio: Some(0.4),
            files_tree_width: Some(260.0),
            files_view: Some("changes".into()),
            projects: vec!["/Users/me/code/app".into(), "/Users/me/code/other".into()],
            project_agents: vec![("/Users/me/code/app".into(), "codex".into())],
            session_names: [("claude:5f2c".to_string(), "the parser rewrite".to_string())].into(),
            session_all: true,
            session_chips: vec!["claude".into(), "omp".into()],
            session_rest: vec!["codex".into()],
            session_groups: SessionGroups {
                by: "agent".into(),
                by_hand: true,
                order: [("agent".to_string(), vec!["agent:omp".to_string(), "agent:claude".to_string()])].into(),
                collapsed: vec!["agent:claude".into()],
                show: None,
            },
            folded: vec!["/Users/me/code/other".into()],
            strip_scope: Some("/Users/me/code/app".into()),
            screen_first: true,
            sidebar_width: Some(300.0),
            sidebar_width_right: Some(270.0),
            sidebar_activity: true,
            sessions: true,
            list_past_off: true,
            sessions_width: Some(280.0),
            usage_month: true,
            goto_recent: vec!["cmd:Split Right".into(), "file:/Users/me/code/app/src/main.rs".into()],
            closed_tabs: vec![ClosedTab {
                title: "build".into(),
                name: Some("build".into()),
                mark: Some("coral:rocket".into()),
                pinned: true,
                kept_with: Some("/Users/me/code/app".into()),
                cwd: Some("/Users/me/code/app".into()),
                agent: Some("claude".into()),
                session: Some("5f2c".into()),
                chat: false,
                chat_command: None,
                seam: None,
                worn: None,
                silent: false,
                section: None,
                kept: None,
                at: None,
            }],
            sidebar_split: Some(0.4),
            sessions_folded: true,
            earlier_open: true,
            parents: [(1, 2)].into(),
            family_open: [(2, false)].into(),
            // A pane that is parked is saved as a tab of one pane, in a list of its own (`t3`: the pile).
            parked: vec![TabState {
                root: NodeState::Leaf { pane: 3, cwd: Some("/tmp".into()) },
                focused: 3,
                name: None,
                kept_with: None,
                pinned: false,
                marks: std::collections::BTreeMap::new(),
                zoomed: None,
                managers: Vec::new(),
                agents: std::collections::BTreeMap::new(),
                floats: Vec::new(),
                panel: None,
            }],
            locked: vec!["/Users/me/code/app".into()],
            past_folded: vec!["/Users/me/code/app".into()],
            viewed: vec![ViewedTick { folder: "/Users/me/code/app".into(), path: "src/main.rs".into(), print: "00ff00ff00ff00ff".into() }],
            limit_waits: vec![LimitWait { thread: "5f2c".into(), name: "build".into(), resets_at: 1_790_000_000, row: None }],
            project_colours: [("/Users/me/code/app".to_string(), "teal".to_string())].into(),
            muted: vec![1, 3],
            list_tabs: vec![ListTab { panes: vec![1, 2], section: Some("Review".into()), opened: Some(1_700_000_000) }],
            list_sections: vec!["Review".into(), "Later".into()],
            computers_folded: vec!["devbox".into(), "studio".into()],
            browsers: vec![2],
            browser_pages: Some(BrowserPages { urls: vec!["https://example.com/".into(), "http://127.0.0.1:8939/".into()], front: 1, ..Default::default() }),
            unstarted: vec![5, 6],
            key_runs_allowed: vec!["~/bin/thing".into()],
            trusted_link_schemes: vec!["vscode".into(), "slack".into()],
            last_editor: Some("zed".into()),
            task_worktree_told: true,
            side_card: Some(SideCardState { dx: -120.0, dy: 36.0, width: Some(520.0), height: Some(420.0) }),
            pane_names: [(4, "api server".to_string())].into(),
            layouts: vec![crate::named_layouts::Layout {
                name: "review".into(),
                project: "/Users/me/code/app".into(),
                tabs: vec![crate::named_layouts::Slot { root: NodeState::Leaf { pane: 1, cwd: None }, run: 7, focused: 1, ..Default::default() }],
                front: Some(0),
                ..Default::default()
            }],
            unknown: Default::default(),
            mended: Default::default(),
            unread: Default::default(),
        };
        let text = serde_json::to_string(&state).unwrap();
        assert_eq!(serde_json::from_str::<State>(&text).unwrap(), state);
        // The line that the first Task says is told once: the layout remembers it, and one that has not told it writes no key (`workspace/isolation.rs`).
        assert!(text.contains(r#""task_worktree_told":true"#), "{text}");
        assert!(!serde_json::to_string(&State::default()).unwrap().contains("task_worktree_told"));
        // The tabs that are muted are written as the numbers of their panes, and a layout with none writes no key (`workspace/tab_mute.rs`).
        assert!(text.contains(r#""muted":[1,3]"#), "{text}");
        assert!(!serde_json::to_string(&State { muted: Vec::new(), ..state.clone() }).unwrap().contains("muted"));
        assert!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().muted.is_empty());
        // The shells that were held back and not yet asked for are written as the numbers of their panes, and a layout with none writes no key (`workspace/lazy_shells.rs`).
        assert!(text.contains(r#""unstarted":[5,6]"#), "{text}");
        assert!(!serde_json::to_string(&State { unstarted: Vec::new(), ..state.clone() }).unwrap().contains("unstarted"));
        assert!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().unstarted.is_empty());
        // The marks that the list at the side keeps of its tabs are written by the numbers of the panes of each tab, and a layout with none writes no key (`workspace/list_sort.rs`).
        assert!(text.contains(r#""list_tabs":[{"panes":[1,2],"section":"Review","opened":1700000000}]"#), "{text}");
        assert!(!serde_json::to_string(&State { list_tabs: Vec::new(), ..state.clone() }).unwrap().contains("list_tabs"));
        assert!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().list_tabs.is_empty());
        // The sections that the person made are written by their names in their order, and a layout with none writes no key (`workspace/list_sections.rs`).
        assert!(text.contains(r#""list_sections":["Review","Later"]"#), "{text}");
        assert!(!serde_json::to_string(&State { list_sections: Vec::new(), ..state.clone() }).unwrap().contains("list_sections"));
        assert!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().list_sections.is_empty());
        // The computers whose heading is folded are written by their names in the order they were folded, and a layout with none writes no key (`workspace/computer_fold_kept_tests.rs`, b4162).
        assert!(text.contains(r#""computers_folded":["devbox","studio"]"#), "{text}");
        assert!(!serde_json::to_string(&State { computers_folded: Vec::new(), ..state.clone() }).unwrap().contains("computers_folded"));
        assert!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().computers_folded.is_empty());
        // The panes that are the Browser are written as their numbers, and a layout with none writes no key (`workspace/browser_view/pane.rs`).
        assert!(text.contains(r#""browsers":[2]"#), "{text}");
        assert!(!serde_json::to_string(&State { browsers: Vec::new(), ..state.clone() }).unwrap().contains("browsers"));
        assert!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().browsers.is_empty());
        // The layouts that a person named are written with the window, and a layout with none writes no key (`workspace/layouts.rs`; the rest is `config/layouts_kept_tests.rs`).
        assert!(text.contains(r#""layouts":[{"name":"review","project":"/Users/me/code/app","tabs":[{"root":{"leaf":{"pane":1"#), "{text}");
        assert!(!serde_json::to_string(&State { layouts: Vec::new(), ..state.clone() }).unwrap().contains("layouts"));
        assert!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().layouts.is_empty());
        // The projects that are locked are written as their folders; the rest is `config/project_lock_state_tests.rs`.
        assert!(text.contains(r#""locked":["/Users/me/code/app"]"#), "{text}");
        // The files marked as viewed are written as a list of ticks, and a layout with none writes no key (`viewed_state_tests`).
        assert!(text.contains(r#""viewed":[{"folder":"/Users/me/code/app","path":"src/main.rs","print":"00ff00ff00ff00ff"}]"#), "{text}");
        assert!(!serde_json::to_string(&State { viewed: Vec::new(), ..state.clone() }).unwrap().contains("viewed"));
        assert!(text.contains(r#""parents":{"1":2}"#), "{text}");
        assert_eq!(serde_json::from_str::<State>(&text).unwrap().family_open.get(&2), Some(&false));
        assert!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().family_open.is_empty());
        assert!(text.contains(r#""parked":[{"root":{"leaf":{"pane":3"#), "{text}");
        assert!(text.contains(r#""limit_waits":[{"thread":"5f2c","name":"build","resets_at":1790000000}]"#), "{text}");
        assert!(!serde_json::to_string(&State { parents: Default::default(), ..state.clone() }).unwrap().contains("parents"));
        assert!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().parents.is_empty());
        // The fold of the Sessions section and the place of its divider (both left over from the section that stood under the tabs, which is gone:
        // the window never writes them now, and a layout that has them is still read). The fold is written when it is folded, whether or not
        // the section is open, and not at all when it is not (which is what every layout from before the fold was kept has).
        assert!(text.contains(r#""sessions_folded":true"#), "{text}");
        let shut = serde_json::to_string(&State { sessions: false, sessions_width: None, ..state.clone() }).unwrap();
        assert!(shut.contains(r#""sessions_folded":true"#), "a shut section keeps its fold: {shut}");
        assert!(!serde_json::to_string(&State { sessions_folded: false, ..state.clone() }).unwrap().contains("sessions_folded"));
        assert!(!serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().sessions_folded);
        // Where the divider under the tabs was put is written as a share of the column, and not at all while it is the automatic
        // place; a layout from before the divider reads as that place.
        assert!(text.contains(r#""sidebar_split":0.4"#), "{text}");
        assert!(!serde_json::to_string(&State { sidebar_split: None, ..state.clone() }).unwrap().contains("sidebar_split"));
        assert_eq!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().sidebar_split, None);
        // The switch of the past sessions is written only where the list left them out (his A1089a): not said means listed, which is what every layout has.
        assert!(text.contains(r#""list_past_off":true"#), "{text}");
        assert!(!serde_json::to_string(&State { list_past_off: false, ..state.clone() }).unwrap().contains("list_past_off"));
        assert!(!serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().list_past_off);
        // The group `Earlier` at the end of the list of tabs is written when it is open, and not at all when it is shut, which is what every
        // layout from before the group has (`build130_tab_list_one_list`).
        assert!(text.contains(r#""earlier_open":true"#), "{text}");
        assert!(!serde_json::to_string(&State { earlier_open: false, ..state.clone() }).unwrap().contains("earlier_open"));
        assert!(!serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().earlier_open);
        // Which view the overview was in is not kept: the doors say which to open.
        assert!(!text.contains("overview"), "{text}");
        // The panel of the sessions has its own place in the layout, apart from the files' and the changes', and is written
        // only when it is open and when it was made another width.
        assert!(text.contains(r#""sessions":true"#) && text.contains(r#""sessions_width":280.0"#));
        let closed = serde_json::to_string(&State { sessions: false, sessions_width: None, ..state.clone() }).unwrap();
        assert!(!closed.contains("sessions\"") && !closed.contains("sessions_width"), "{closed}");
        // The switch of the Usage block (7 days or 30) is written when it is at 30 days, and not at all when it is at 7, which is what
        // every layout has.
        assert!(text.contains(r#""usage_month":true"#), "{text}");
        assert!(!serde_json::to_string(&State { usage_month: false, ..state.clone() }).unwrap().contains("usage_month"));
        // A tab saved before the marks is read without them, and one without
        // marks is written without the field.
        let old = r#"{"tabs":[{"root":{"leaf":{"pane":1,"cwd":null}},"focused":1}]}"#;
        assert!(serde_json::from_str::<State>(old).unwrap().tabs[0].marks.is_empty());
        let plain = State { tabs: vec![TabState { marks: Default::default(), ..state.tabs[0].clone() }], ..state.clone() };
        assert!(!serde_json::to_string(&plain).unwrap().contains("marks"));
        // The project a tab is kept with is written (as `pinned`, as it always was), and a tab that is kept with none
        // writes none.
        assert!(text.contains(r#""pinned":"/Users/me/code/app""#));
        let free = State { tabs: vec![TabState { kept_with: None, ..state.tabs[0].clone() }], ..state.clone() };
        assert!(!serde_json::to_string(&free).unwrap().contains("pinned"));
        assert_eq!(serde_json::from_str::<State>(old).unwrap().tabs[0].kept_with, None);
        // A tab pinned to the start of the row says so; one that is not writes nothing, and a layout from before
        // there were pinned tabs reads as having none, and no closed tabs.
        assert!(text.contains(r#""pin":true"#));
        let loose = State {
            tabs: vec![TabState { pinned: false, ..state.tabs[0].clone() }],
            closed_tabs: Vec::new(),
            ..state.clone()
        };
        assert!(!serde_json::to_string(&loose).unwrap().contains("\"pin\""));
        assert!(!serde_json::from_str::<State>(old).unwrap().tabs[0].pinned);
        assert!(serde_json::from_str::<State>(old).unwrap().closed_tabs.is_empty());
        // A zoomed pane is written as `zoom`, comes back as the same pane, and a tab with none (or a layout from before
        // panes could be zoomed) writes and reads none.
        assert!(text.contains(r#""zoom":2"#));
        let unzoomed = State { tabs: vec![TabState { zoomed: None, ..state.tabs[0].clone() }], ..state.clone() };
        assert!(!serde_json::to_string(&unzoomed).unwrap().contains("zoom"));
        assert_eq!(serde_json::from_str::<State>(old).unwrap().tabs[0].zoomed, None);
        assert_eq!(serde_json::from_str::<State>(&text).unwrap().tabs[0].zoomed, Some(2));
        // The panes marked as managers are written as `managers`; a tab with none writes none, and a layout from before reads none.
        assert!(text.contains(r#""managers":[2]"#));
        let unmanaged = State { tabs: vec![TabState { managers: Vec::new(), ..state.tabs[0].clone() }], ..state.clone() };
        assert!(!serde_json::to_string(&unmanaged).unwrap().contains("managers"));
        assert!(serde_json::from_str::<State>(old).unwrap().tabs[0].managers.is_empty());
        assert_eq!(serde_json::from_str::<State>(&text).unwrap().tabs[0].managers, vec![2]);
        assert!(text.contains(r#""closed_tabs":[{"title":"build""#));
        assert!(text.contains(r#""name":"build""#));
        assert!(text.contains(r#""style":"dropdown""#));
        assert!(text.contains(r#""fullscreen":true"#));
        assert!(text.contains(r#""rail_side":"left""#));
        assert!(text.contains(r#""rail_at":0.25"#));
        // The order of the rail that was chosen is written as its word, and when it is the one that every layout has, not at all.
        assert!(text.contains(r#""rail_sort":"order""#));
        assert!(!serde_json::to_string(&State { rail_sort: None, ..state.clone() }).unwrap().contains("rail_sort"));
        assert!(text.contains(r#""files":true"#));
        assert!(text.contains(r#""files_width":310.0"#));
        // MENDED to the new fact (his A1089a, rule 8): the work panel's width is kept as a share of the room and the tree's column in its Files tab as points, beside the older key.
        assert!(text.contains(r#""files_ratio":0.4"#));
        assert!(text.contains(r#""files_tree_width":260.0"#));
        assert!(text.contains(r#""files_view":"changes""#));
        assert!(text.contains(r#""projects":["/Users/me/code/app","/Users/me/code/other"]"#));
        // Not shown is not written, and a layout without the field is read as that.
        // MENDED to the new fact (his A1089a, rule 8): the share and the tree's width are keys that begin with `files` too, so a layout with the panel shut keeps none of the three.
        assert!(!serde_json::to_string(&State { files: false, files_width: None, files_ratio: None, files_tree_width: None, files_view: None, ..state.clone() }).unwrap().contains("files"));
        // A width that was never chosen is not written, and nor is a view that was not.
        assert!(!serde_json::to_string(&State { files_width: None, ..state.clone() }).unwrap().contains("files_width"));
        assert!(!serde_json::to_string(&State { files_ratio: None, ..state.clone() }).unwrap().contains("files_ratio"));
        assert!(!serde_json::to_string(&State { files_tree_width: None, ..state.clone() }).unwrap().contains("files_tree_width"));
        assert!(!serde_json::to_string(&State { files_view: None, ..state.clone() }).unwrap().contains("files_view"));
        // No projects, none written.
        assert!(!serde_json::to_string(&State { projects: Vec::new(), ..state.clone() }).unwrap().contains("projects"));
        // The names given to sessions are written as they are, and when there are none, not at all.
        assert!(text.contains(r#""session_names":{"claude:5f2c":"the parser rewrite"}"#));
        assert!(!serde_json::to_string(&State { session_names: Default::default(), ..state.clone() }).unwrap().contains("session_names"));
        // What the list of sessions was asked to be: written when it is not the plain list, and not at all when it is.
        assert!(text.contains(r#""session_all":true"#));
        assert!(text.contains(r#""session_chips":["claude","omp"]"#));
        let plain = serde_json::to_string(&State { session_all: false, session_chips: Vec::new(), ..state.clone() }).unwrap();
        assert!(!plain.contains("session_all") && !plain.contains("session_chips"));
        // The agents whose other sessions the list brings are written as their names, and none at all when none was asked for.
        assert!(text.contains(r#""session_rest":["codex"]"#));
        assert!(!serde_json::to_string(&State { session_rest: Vec::new(), ..state.clone() }).unwrap().contains("session_rest"));
        // The groups of the list are written as the way, the order the person gave and the folded ones, and a list as it begins writes no key; a word of
        // a newer build that this one does not know is read as it is and does no harm (`workspace/card/session_groups.rs` turns it into no groups).
        assert!(text.contains(r#""session_groups":{"by":"agent","by_hand":true,"order":{"agent":["agent:omp","agent:claude"]},"collapsed":["agent:claude"]}"#), "{text}");
        assert!(!serde_json::to_string(&State { session_groups: SessionGroups::default(), ..state.clone() }).unwrap().contains("session_groups"));
        assert!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().session_groups.is_default());
        assert_eq!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[],"session_groups":{"by":"colour","later":1}}"#).unwrap().session_groups.by, "colour");
        // What the rows say under `Show` (b3720): rows as they begin write no key, and the pieces that were switched on are written and read back.
        let shown = State { session_groups: SessionGroups { show: Some(vec!["branch".into(), "pr".into()]), ..SessionGroups::default() }, ..state.clone() };
        let written = serde_json::to_string(&shown).unwrap();
        assert!(written.contains(r#""session_groups":{"show":["branch","pr"]}"#), "{written}");
        assert_eq!(serde_json::from_str::<State>(&written).unwrap().session_groups.show, Some(vec!["branch".to_string(), "pr".to_string()]));
        assert_eq!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().session_groups.show, None);
        // The projects that were folded likewise.
        assert!(text.contains(r#""folded":["/Users/me/code/other"]"#));
        // (`sessions_folded` has the word in it too, so the key is looked for with its quotes.)
        assert!(!serde_json::to_string(&State { folded: Vec::new(), ..state.clone() }).unwrap().contains(r#""folded":"#));
        // The project the strip was scoped to is written as its folder, and a strip of every project writes no key (`workspace/strip_scope.rs`): a layout from before the chip reads as that.
        assert!(text.contains(r#""strip_scope":"/Users/me/code/app""#), "{text}");
        assert!(!serde_json::to_string(&State { strip_scope: None, ..state.clone() }).unwrap().contains("strip_scope"));
        assert_eq!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().strip_scope, None);
    }

    // MENDED to the new fact (A979e, his «по умолчанию … вертикальная»): "the tabs are along the top unless the config says vertical" was said of every window; a person's own window has the
    // list until the file says otherwise (`TabsLayout::UNTIL_SAID`, pinned in `config::default_look_tests`). The half that stays is the window of a script and of a unit test, held under
    // `OwnWindow::scripted()`, and a file that says `horizontal` keeps the strip in a person's own window too.
    #[test]
    fn the_tabs_are_along_the_top_in_a_window_that_a_script_drives_unless_the_config_says_vertical() {
        let _script = OwnWindow::scripted();
        assert_eq!(Config::parse("").unwrap().tabs, TabsLayout::Horizontal);
        assert_eq!(Config::parse("tabs = \"vertical\"").unwrap().tabs, TabsLayout::Vertical);
        assert_eq!(Config::parse("tabs = \"horizontal\"").unwrap().tabs, TabsLayout::Horizontal);
        assert!(Config::parse("tabs = \"diagonal\"").is_err());
        let _own = OwnWindow::now();
        assert_eq!(Config::parse("tabs = \"horizontal\"").unwrap().tabs, TabsLayout::Horizontal, "a person who chose the strip keeps it");
    }

    #[test]
    fn the_browser_panel_comes_up_by_itself_unless_the_config_says_manual() {
        assert_eq!(Config::parse("").unwrap().browser_panel, BrowserPanel::Auto);
        assert_eq!(Config::parse("browser_panel = \"manual\"").unwrap().browser_panel, BrowserPanel::Manual);
        assert_eq!(Config::parse("browser_panel = \"auto\"").unwrap().browser_panel, BrowserPanel::Auto);
        assert!(Config::parse("browser_panel = \"sometimes\"").is_err());
        assert_eq!((BrowserPanel::Auto.word(), BrowserPanel::Manual.word()), ("auto", "manual"));
    }

    #[test]
    fn the_browser_view_is_what_the_file_says_and_nothing_when_it_says_nothing() {
        assert_eq!(Config::parse("").unwrap().browser_view, None);
        assert_eq!(Config::parse("browser_view = \"native\"").unwrap().browser_view, Some(BrowserView::Native));
        assert_eq!(Config::parse("browser_view = \"mirror\"").unwrap().browser_view, Some(BrowserView::Mirror));
        assert!(Config::parse("browser_view = \"both\"").is_err());
    }

    #[test]
    fn the_example_of_browser_view_in_the_file_text_is_the_default_and_does_not_advertise_the_way_back() {
        let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# browser_view")).map(|line| format!("{}\n", &line[2..])).collect();
        assert_eq!(Config::parse(&line).unwrap().browser_view, Some(BrowserView::Native), "the example is the default, so a person who uncomments it changes nothing");
        let said: Vec<&str> = TEMPLATE.lines().skip_while(|line| !line.contains("What the pages you open in the Browser are drawn by")).take_while(|line| !line.starts_with("# browser_view")).collect();
        assert!(!said.is_empty(), "the example has words before it");
        assert!(!said.iter().any(|line| line.to_lowercase().contains("mirror")), "the way back is not advertised in the file text: {said:?}");
    }

    #[test]
    fn the_diff_is_one_under_the_other_unless_the_config_says_split() {
        let config = Config::parse("").unwrap();
        // MENDED to the new fact: the pin of the prototype's key (default false, `true` read) left this test with the prototype; the next test holds what is left of the key.
        assert_eq!(config.diff_view, DiffView::Unified);
        assert_eq!(Config::parse("diff_view = \"split\"").unwrap().diff_view, DiffView::Split);
        assert!(Config::parse("diff_view = \"diagonal\"").is_err());
        assert_eq!((DiffView::Unified.word(), DiffView::Split.word()), ("unified", "split"));
        // What the sidebar keeps is in the layout only once it differs from what it starts as.
        let state = State { sidebar_width: Some(300.0), sidebar_activity: true, ..State::default() };
        let text = serde_json::to_string(&state).unwrap();
        assert!(text.contains("sidebar_width") && text.contains("sidebar_activity"));
        let plain = serde_json::to_string(&State::default()).unwrap();
        assert!(!plain.contains("sidebar"));
        assert_eq!(serde_json::from_str::<State>(&text).unwrap(), state);
    }

    #[test]
    fn a_tab_says_its_branch_and_its_last_message_unless_the_config_says_which_facts() {
        use crate::facts::Shown;
        assert_eq!(Config::parse("").unwrap().tab_facts, Shown::default());
        assert_eq!(Config::default().tab_facts, Shown::default());
        assert_eq!(Config::parse("tab_facts = [\"branch\", \"ports\", \"last\"]").unwrap().tab_facts, Shown::all().with(crate::facts::Fact::Pr, false));
        assert_eq!(Config::parse("tab_facts = []").unwrap().tab_facts, Shown::none(), "none at all is a choice too");
        assert!(Config::parse("tab_facts = [\"mood\"]").is_err(), "a word that is none of the facts is a mistake of the file");
        assert!(Config::parse("tab_facts = \"branch\"").is_err(), "and so is a word where a list is wanted");
    }

    #[test]
    fn the_interface_is_as_big_as_it_was_and_as_roomy_unless_the_config_says_more() {
        assert_eq!(Config::parse("").unwrap().ui_scale, UiScale(100));
        assert_eq!(Config::default().ui_scale, UiScale(100));
        assert_eq!(Config::parse("").unwrap().density, Density::Comfortable);
        assert_eq!(Config::parse("ui_scale = 125\ndensity = \"compact\"").unwrap().ui_scale, UiScale(125));
        assert_eq!(Config::parse("density = \"compact\"").unwrap().density, Density::Compact);
        for word in ["comfortable", "compact"] {
            let density = Config::parse(&format!("density = \"{word}\"")).unwrap().density;
            assert_eq!(density.word(), word);
        }
        // A number between the steps goes to the nearest; one out of the range, to its end.
        assert_eq!(Config::parse("ui_scale = 112").unwrap().ui_scale, UiScale(110));
        assert_eq!(Config::parse("ui_scale = 113").unwrap().ui_scale, UiScale(115));
        assert_eq!(Config::parse("ui_scale = 10").unwrap().ui_scale, UiScale(85));
        assert_eq!(Config::parse("ui_scale = 900").unwrap().ui_scale, UiScale(140));
        assert!(Config::parse("ui_scale = \"big\"").is_err(), "a word is a mistake of the file");
        assert!(Config::parse("density = \"tight\"").is_err(), "a word that is not one of the two is a mistake of the file");
    }

    #[test]
    fn the_scale_steps_by_five_and_stops_at_its_ends() {
        assert_eq!(UiScale(100).stepped(true), UiScale(105));
        assert_eq!(UiScale(100).stepped(false), UiScale(95));
        assert_eq!(UiScale(140).stepped(true), UiScale(140));
        assert_eq!(UiScale(85).stepped(false), UiScale(85));
        // Every step of the range is reached from the one before.
        let mut seen = vec![UiScale(85)];
        while seen.last().unwrap().0 < UiScale::MOST {
            seen.push(seen.last().unwrap().stepped(true));
        }
        assert_eq!(seen.len(), 12);
    }

    #[test]
    fn the_agent_icons_are_plain_unless_the_config_says_another_word() {
        // A681 (the owner, 2026-11-09: «у нас по дефолту это плейн»; mended to the NEW fact: this pin said `colour`): a file that says nothing gets the plain look, and a file
        // that says one of the words of the looks that were (`brand`, `tile`, `cards`) keeps colour, which they are read as: nobody is moved to plain by the change of the default.
        assert_eq!(Config::parse("").unwrap().agent_icons, AgentIcons::Plain);
        assert_eq!(Config::parse("tabs = \"vertical\"").unwrap().agent_icons, AgentIcons::Plain, "a file of other keys");
        assert_eq!(Config::default().agent_icons, AgentIcons::Plain);
        for old in ["brand", "tile", "cards"] {
            assert_eq!(Config::parse(&format!("agent_icons = \"{old}\"")).unwrap().agent_icons, AgentIcons::Colour, "a file that says {old} keeps colour");
        }
    }

    #[test]
    fn the_old_words_of_the_agent_icons_are_read_as_colour_and_the_two_looks_keep_their_own_words() {
        // A681 (the owner, 2026-11-09): two looks only. `brand`, `tile` and `cards` were looks of their own; a file that says one of them keeps the nearest look that shows the
        // agent's colour, and what the app writes for a look is only ever `plain` or `colour`.
        for (word, icons) in [
            ("plain", AgentIcons::Plain),
            ("colour", AgentIcons::Colour),
            ("color", AgentIcons::Colour),
            ("brand", AgentIcons::Colour),
            ("tile", AgentIcons::Colour),
            ("cards", AgentIcons::Colour),
        ] {
            assert_eq!(Config::parse(&format!("agent_icons = \"{word}\"")).unwrap().agent_icons, icons, "{word}");
            assert_eq!(Config::parse(&format!("agent_icons = \"{}\"", icons.word())).unwrap().agent_icons, icons, "{word}");
        }
        assert_eq!((AgentIcons::Plain.word(), AgentIcons::Colour.word()), ("plain", "colour"));
        assert!(Config::parse("agent_icons = \"loud\"").is_err(), "a word that is not one of the six is a mistake of the file");
    }

    #[test]
    fn the_rail_is_on_the_right_when_there_are_agents_and_the_window_is_away() {
        let config = Config::parse("").unwrap();
        assert_eq!(config.rail.show, RailShow::Auto);
        assert_eq!(config.rail.side, RailSide::Right);
        let config = Config::parse("[rail]\nshow = \"never\"\nside = \"left\"").unwrap();
        assert_eq!(config.rail.show, RailShow::Never);
        assert_eq!(config.rail.side, RailSide::Left);
        assert!(Config::parse("[rail]\nshow = \"sometimes\"").is_err());
        assert!(Config::parse("[rail]\nside = \"top\"").is_err());
    }

    // MENDED to the new fact (his A1107a, the form `rail_outside`: `hide_default`): the agents that run outside Cursio are NOT on the rail until a person turns `outside` on; this pin said the
    // opposite (`..._are_shown_unless_the_user_says_not`, a file that said nothing showed them).
    #[test]
    fn agents_that_run_outside_cursio_are_hidden_unless_the_user_turns_them_on() {
        assert!(!Config::default().rail.outside, "the program's own default");
        assert!(!Config::parse("").unwrap().rail.outside, "a file that says nothing gets the new default");
        assert!(!Config::parse("[rail]\nshow = \"never\"").unwrap().rail.outside, "so does a file that speaks of the rail and not of this key");
        assert!(!Config::parse("[rail]\noutside = false").unwrap().rail.outside);
        assert!(Config::parse("[rail]\noutside = true").unwrap().rail.outside, "a file that says true keeps them");
        assert!(Config::parse("[rail]\noutside = \"no\"").is_err());
    }

    #[test]
    fn the_switch_for_agents_outside_cursio_is_written_as_the_one_key_and_read_back_and_the_sample_says_the_default() {
        // What Settings writes when the switch is turned on over a file that has none: this key, in the table of the rail, and nothing else.
        let on = crate::config_edit::apply("", &crate::config_edit::Pick::RailOutside(true).changes()).unwrap();
        assert!(on.contains("[rail]") && on.contains("outside = true"), "{on}");
        assert!(Config::parse(&on).unwrap().rail.outside);
        // Turned off again, the file says it and the config reads it.
        let off = crate::config_edit::apply(&on, &crate::config_edit::Pick::RailOutside(false).changes()).unwrap();
        assert!(off.contains("outside = false") && !Config::parse(&off).unwrap().rail.outside, "{off}");
        // The sample is all comments, so a file made from it is the default; its line for the key is read apart, under the table that it belongs to.
        assert!(!Config::parse(TEMPLATE).unwrap().rail.outside);
        let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# outside =")).map(|line| format!("{}\n", &line[2..])).collect();
        assert_eq!(line.lines().count(), 1, "one sample line for the key");
        assert_eq!(Config::parse(&format!("[rail]\n{line}")).unwrap().rail.outside, Config::default().rail.outside, "the sample line says the default");
    }

    #[test]
    fn the_taps_for_the_pull_are_on_unless_the_user_says_not() {
        assert!(Config::parse("").unwrap().rail.haptics);
        assert!(Config::parse("[rail]\nshow = \"never\"").unwrap().rail.haptics);
        assert!(!Config::parse("[rail]\nhaptics = false").unwrap().rail.haptics);
        assert!(Config::parse("[rail]\nhaptics = true").unwrap().rail.haptics);
        assert!(Config::parse("[rail]\nhaptics = \"no\"").is_err());
    }

    #[test]
    fn the_rail_peeks_briefly_unless_the_user_says_never() {
        assert_eq!(Config::parse("").unwrap().rail.peeks, RailPeeks::Briefly);
        assert_eq!(Config::parse("[rail]\nshow = \"never\"").unwrap().rail.peeks, RailPeeks::Briefly);
        assert_eq!(Config::parse("[rail]\npeeks = \"never\"").unwrap().rail.peeks, RailPeeks::Never);
        assert_eq!(Config::parse("[rail]\npeeks = \"briefly\"").unwrap().rail.peeks, RailPeeks::Briefly);
        assert!(Config::parse("[rail]\npeeks = \"always\"").is_err());
        assert_eq!((RailPeeks::Briefly.word(), RailPeeks::Never.word()), ("briefly", "never"));
    }

    #[test]
    fn the_keys_of_the_tiles_are_on_unless_the_user_says_not() {
        assert!(Config::parse("").unwrap().rail.tile_keys);
        assert!(Config::parse("[rail]\nshow = \"never\"").unwrap().rail.tile_keys);
        assert!(!Config::parse("[rail]\ntile_keys = false").unwrap().rail.tile_keys);
        assert!(Config::parse("[rail]\ntile_keys = true").unwrap().rail.tile_keys);
        assert!(Config::parse("[rail]\ntile_keys = \"no\"").is_err());
    }

    #[test]
    fn prices_are_the_users_and_there_are_none_until_he_gives_them() {
        let config = Config::parse("").unwrap();
        assert_eq!(config.usage.currency, "$");
        assert_eq!(config.usage.prices(), [None, None, None]);
        let config = Config::parse(
            "[usage]\ncurrency = \"€\"\nclaude = { fresh = 3.0, out = 15.0, cached = 0.3 }\ncodex = { out = 10.0 }",
        )
        .unwrap();
        assert_eq!(config.usage.currency, "€");
        assert_eq!(config.usage.claude, Some(Price { fresh: 3.0, out: 15.0, cached: 0.3 }));
        assert_eq!(config.usage.codex, Some(Price { out: 10.0, ..Price::default() }));
        assert_eq!(config.usage.omp, None);
        assert!(Config::parse("[usage]\nclaude = 3").is_err());
    }

    #[test]
    fn pointing_at_the_screen_is_on_with_a_key_and_can_be_set() {
        let config = Config::parse("").unwrap();
        assert!(config.region.enabled);
        assert!(config.region.talk);
        assert_eq!(config.region.key, "ctrl-alt-p");
        let config = Config::parse("[region]\nenabled = false\nkey = \"ctrl-alt-o\"\ntalk = false").unwrap();
        assert!(!config.region.enabled);
        assert!(!config.region.talk);
        assert_eq!(config.region.key, "ctrl-alt-o");
        assert!(Config::parse("[region]\nenabled = 3").is_err());
    }

    #[test]
    fn a_layout_written_before_machines_still_loads() {
        let old = r#"{"server_id":7,"active":0,"tabs":[],"appearance":"dark"}"#;
        let state: State = serde_json::from_str(old).unwrap();
        assert!(state.machines.is_empty());
        assert_eq!(state.machine, None);
        assert_eq!(state.style, None);
        assert_eq!(state.fullscreen, None);
        assert_eq!(state.rail_side, None);
        assert_eq!(state.rail_at, None);
        assert_eq!(state.rail_sort, None);
        assert!(!state.files);
        assert_eq!(state.files_width, None);
        assert_eq!(state.files_view, None);
        assert!(!state.sessions);
        assert_eq!(state.sessions_width, None);
        // A layout from before the divider and the fold of the Sessions section kept neither: the automatic place, and open rows.
        assert_eq!(state.sidebar_split, None);
        assert!(!state.sessions_folded);
        // The Usage block of a layout that was written before it had a switch is told for 7 days, as it was.
        assert!(!state.usage_month);
        assert!(state.projects.is_empty());
        assert!(state.session_names.is_empty());
        assert!(!state.session_all && state.session_chips.is_empty() && state.session_rest.is_empty());
        assert!(state.folded.is_empty());
    }

    #[test]
    fn the_usage_block_is_told_for_30_days_only_where_the_layout_says_so() {
        assert!(!serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().usage_month);
        assert!(!serde_json::from_str::<State>(r#"{"usage_month":false}"#).unwrap().usage_month);
        let month: State = serde_json::from_str(r#"{"usage_month":true}"#).unwrap();
        assert!(month.usage_month);
        // It is kept as it was left: written, read, and written again, it is still 30 days; and a plain layout stays plain.
        let again: State = serde_json::from_str(&serde_json::to_string(&month).unwrap()).unwrap();
        assert!(again.usage_month);
        assert!(!serde_json::to_string(&State::default()).unwrap().contains("usage_month"));
    }

    #[test]
    fn a_layout_written_before_tabs_had_names_still_loads() {
        let old = r#"{"server_id":7,"active":0,"tabs":[
            {"root":{"leaf":{"pane":1,"cwd":null}},"focused":1}]}"#;
        let state: State = serde_json::from_str(old).unwrap();
        assert_eq!(state.tabs.len(), 1);
        assert_eq!(state.tabs[0].name, None);
        // A tab without a name does not write one.
        let text = serde_json::to_string(&state).unwrap();
        assert!(!text.contains("name"), "{text}");
    }

    #[test]
    fn the_bell_flashes_unless_told_not_to() {
        assert!(Config::parse("").unwrap().terminal.visual_bell);
        let quiet = Config::parse("[terminal]\nvisual_bell = false").unwrap();
        assert!(!quiet.terminal.visual_bell);
    }

    #[test]
    fn an_answer_can_be_taken_back_for_two_seconds_and_the_inbox_has_a_key() {
        let config = Config::parse("").unwrap();
        // Mended to the NEW fact (b1929): the inbox has its key from the start everywhere but on Windows, where none is set until the switch on the Shortcuts page sets it.
        assert_eq!((config.rail.undo, config.rail.key.as_str()), (2.0, if cfg!(windows) { "" } else { "ctrl-alt-i" }));
        let config = Config::parse("[rail]\nundo = 99\nkey = \"\"").unwrap();
        assert_eq!((config.rail.undo, config.rail.key.as_str()), (10.0, ""));
        assert_eq!(Config::parse("[rail]\nundo = -3").unwrap().rail.undo, 0.0);
        assert_eq!(Config::parse("[rail]\nundo = 0").unwrap().rail.undo, 0.0);
        assert_eq!(Config::parse("[rail]\nundo = nan").unwrap().rail.undo, 2.0);
        assert_eq!(Config::parse("[rail]\nundo = 1.5").unwrap().rail.undo, 1.5);
    }

    #[test]
    fn what_is_selected_is_copied_unless_told_not_to() {
        assert!(!Config::default().terminal.copy_on_select);
        assert!(!Config::parse("").unwrap().terminal.copy_on_select);
        assert!(TEMPLATE.contains("# copy_on_select = false"));
        let turns_on = Config::parse("[terminal]\ncopy_on_select = true").unwrap();
        assert!(turns_on.terminal.copy_on_select);
        let keeps = Config::parse("[terminal]\ncopy_on_select = false").unwrap();
        assert!(!keeps.terminal.copy_on_select);
        // The other settings of the table are not lost for it.
        assert_eq!(keeps.terminal.scrollback, 10_000);
    }

    #[test]
    fn option_as_meta_parses_left_right_both_on_off_none_and_booleans_without_error() {
        for word in ["\"left\"", "\"right\"", "\"both\"", "\"on\"", "\"LEFT\"", "true"] {
            let cfg = Config::parse(&format!("[terminal]\noption_as_meta = {word}\n")).unwrap();
            assert!(cfg.terminal.option_as_meta, "{word} should parse as On (true)");
            let top = Config::parse(&format!("option_as_meta = {word}\n")).unwrap();
            assert!(top.terminal.option_as_meta, "top-level {word} should parse as On (true)");
        }
        for word in ["\"off\"", "\"none\"", "\"OFF\"", "false"] {
            let cfg = Config::parse(&format!("[terminal]\noption_as_meta = {word}\n")).unwrap();
            assert!(!cfg.terminal.option_as_meta, "{word} should parse as Off (false)");
            let top = Config::parse(&format!("option_as_meta = {word}\n")).unwrap();
            assert!(!top.terminal.option_as_meta, "top-level {word} should parse as Off (false)");
        }
    }

    #[test]
    fn terminal_min_contrast_and_paste_confirm_are_on_by_default_and_configurable() {
        let def = Config::parse("").unwrap();
        assert!(def.terminal.terminal_min_contrast);
        assert!(def.terminal.paste_confirm);
        assert!(TEMPLATE.contains("# terminal_min_contrast = true"));
        assert!(TEMPLATE.contains("# paste_confirm = true"));
        let off = Config::parse("[terminal]\nterminal_min_contrast = false\npaste_confirm = false\n").unwrap();
        assert!(!off.terminal.terminal_min_contrast);
        assert!(!off.terminal.paste_confirm);
        let top_off = Config::parse("terminal_min_contrast = false\npaste_confirm = false\n").unwrap();
        assert!(!top_off.terminal.terminal_min_contrast);
        assert!(!top_off.terminal.paste_confirm);
    }

    #[test]
    fn commands_are_kept_at_once_and_continued_and_read_from_the_shells_own_place_unless_told_otherwise() {
        let none = Config::parse("").unwrap().terminal;
        assert!(none.history_at_once && none.suggest && none.tab_menu);
        assert_eq!(none.history_file, "");
        let told = Config::parse("[terminal]\nhistory_at_once = false\nsuggest = false\ntab_menu = false\nhistory_file = \"~/h\"").unwrap().terminal;
        assert!(!told.history_at_once && !told.suggest && !told.tab_menu);
        assert_eq!(told.history_file, "~/h");
        assert_eq!(told.scrollback, 10_000, "the rest of the table is not lost");
    }

    #[test]
    fn a_shell_says_where_its_commands_are_and_they_are_shown_as_blocks_but_not_told_of_unless_asked() {
        let none = Config::parse("").unwrap().terminal;
        assert!(none.shell_integration && none.command_blocks && !none.transient_prompts && !none.notify_commands);
        let told = Config::parse("[terminal]\nshell_integration = false\ncommand_blocks = false\ntransient_prompts = true\nnotify_commands = true").unwrap().terminal;
        assert!(!told.shell_integration && !told.command_blocks && told.transient_prompts && told.notify_commands);
        assert!(TEMPLATE.contains("# transient_prompts = false"));
        assert_eq!(told.scrollback, 10_000, "the rest of the table is not lost");
    }

    #[test]
    fn the_scrollback_that_is_kept_on_disk_is_five_thousand_lines_unless_told_otherwise() {
        assert_eq!(Config::parse("").unwrap().terminal.scrollback_saved, 5_000);
        assert_eq!(Config::parse("[terminal]\nscrollback_saved = 0").unwrap().terminal.scrollback_saved, 0);
        assert_eq!(Config::parse("[terminal]\nscrollback_saved = 20000").unwrap().terminal.scrollback_saved, 20_000);
        assert_eq!(Config::parse("[terminal]\nscrollback_saved = 99999999").unwrap().terminal.scrollback_saved, crate::scrollsave::MOST_LINES);
        assert!(TEMPLATE.contains("# scrollback_saved = 5000"));
    }

    #[test]
    fn migrate_projects_collapses_live_and_archived_copies_to_main_project_and_preserves_pane_cwd() {
        use std::path::PathBuf;
        let tmp = std::env::temp_dir().join(format!("cursio-config-mig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let repo = tmp.join("app");
        let live_copy = tmp.join("custom-wt/feat-a");
        std::fs::create_dir_all(repo.join(".git/worktrees/feat-a")).unwrap();
        std::fs::create_dir_all(&live_copy).unwrap();
        std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(live_copy.join(".git"), format!("gitdir: {}\n", repo.join(".git/worktrees/feat-a").display())).unwrap();
        std::fs::write(repo.join(".git/worktrees/feat-a/commondir"), "../..\n").unwrap();
        std::fs::write(repo.join(".git/worktrees/feat-a/HEAD"), "ref: refs/heads/feat-a\n").unwrap();

        let archived_copy = tmp.join("app-worktrees/old-task");
        let home = tmp.join("home");
        std::fs::create_dir_all(&home).unwrap();

        let mut state = State {
            projects: vec![
                live_copy.clone(),
                repo.clone(),
                archived_copy.clone(),
                home.clone(),
                PathBuf::from("/"),
            ],
            folded: vec![archived_copy.clone(), repo.clone()],
            strip_scope: Some(live_copy.clone()),
            tabs: vec![TabState {
                root: NodeState::Leaf { pane: 1, cwd: Some(live_copy.to_string_lossy().into_owned()) },
                focused: 1,
                name: None,
                kept_with: Some(live_copy.to_string_lossy().into_owned()),
                marks: std::collections::BTreeMap::new(),
                pinned: false,
                zoomed: None,
                managers: Vec::new(),
                agents: std::collections::BTreeMap::new(),
                floats: Vec::new(),
                panel: None,
            }],
            closed_tabs: vec![ClosedTab {
                title: "old".into(),
                name: None,
                kept_with: Some(archived_copy.to_string_lossy().into_owned()),
                cwd: Some(archived_copy.to_string_lossy().into_owned()),
                agent: None,
                session: None,
                chat: false,
                chat_command: None,
                seam: None,
                worn: None,
                silent: false,
                section: None,
                kept: None,
                at: None,
                mark: None,
                pinned: false,
            }],
            ..State::default()
        };
        state.migrate_projects(Some(&home));
        assert_eq!(state.projects.len(), 1);
        assert!(crate::projects::same_folder(&state.projects[0], &repo));
        assert_eq!(state.folded.len(), 1);
        assert!(crate::projects::same_folder(&state.folded[0], &repo));
        // The strip's scope, picked in a copy of the project, is the project.
        assert!(crate::projects::same_folder(state.strip_scope.as_deref().expect("a scope stays a scope"), &repo));
        assert!(crate::projects::same_folder(
            std::path::Path::new(state.tabs[0].kept_with.as_deref().unwrap()),
            &repo
        ));
        assert!(crate::projects::same_folder(
            std::path::Path::new(state.closed_tabs[0].kept_with.as_deref().unwrap()),
            &repo
        ));
        // Pane working folders are preserved as the copy roots.
        match &state.tabs[0].root {
            NodeState::Leaf { cwd, .. } => assert_eq!(cwd.as_deref(), Some(live_copy.to_string_lossy().as_ref())),
            _ => panic!("expected leaf"),
        }
        assert_eq!(state.closed_tabs[0].cwd.as_deref(), Some(archived_copy.to_string_lossy().as_ref()));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn saved_agent_round_trips_and_old_state_json_loads_and_resume_agents_defaults_on() {
        assert!(Config::default().resume_agents());
        assert!(Config::parse("").unwrap().resume_agents());
        assert!(!Config::parse("resume_agents = false\n").unwrap().resume_agents());
        assert!(!Config::parse("[terminal]\nresume_agents = false\n").unwrap().resume_agents());

        // An older state.json without `agents` deserializes with an empty map and omits `agents` when re-serialized.
        let legacy_json = r#"{"server_id":7,"active":0,"tabs":[{"root":{"leaf":{"pane":1,"cwd":"/tmp"}},"focused":1}]}"#;
        let legacy: State = serde_json::from_str(legacy_json).expect("legacy state loads");
        assert!(legacy.tabs[0].agents.is_empty());
        let reserialized = serde_json::to_string(&legacy).unwrap();
        assert!(!reserialized.contains("\"agents\""));

        // A TabState with SavedAgent entries round-trips cleanly.
        let mut state = legacy;
        state.tabs[0].agents.insert(
            1,
            SavedAgent {
                product: Some(crate::sessions::Product::Claude),
                agent: "Claude Code".to_string(),
                command: Some("claude --dangerously-skip-permissions".to_string()),
                session: Some("sess-123".to_string()),
                chat: false,
                seen_at: 1_760_000_000,
                seam: None,
                began_at: Some(1_759_999_000),
                picks: vec![SavedPick { id: "model".to_string(), category: "model".to_string(), current: "opus".to_string(), first: "sonnet".to_string() }],
                worn: Some("Arithmetic".to_string()),
                page: false,
                cold: false,
                in_turn: false,
                spoken: true,
            },
        );
        state.tabs[0].agents.insert(
            2,
            SavedAgent { agent: "Codex".to_string(), chat: true, seam: Some("Continued with Codex \u{b7} Summary".to_string()), ..SavedAgent::default() },
        );
        let json = serde_json::to_string(&state).unwrap();
        assert!(!json.contains("\"seam\":null"), "a Thread that was never switched writes no seam: {json}");
        assert!(!json.contains("\"began_at\":null") && !json.contains("\"picks\":[]"), "a Thread that holds no picks writes no start time and no picks: {json}");
        assert!(json.matches("\"worn\"").count() == 1 && !json.contains("\"worn\":null"), "only the pane that wears a name writes one: {json}");
        let back: State = serde_json::from_str(&json).unwrap();
        assert_eq!(back.tabs[0].agents, state.tabs[0].agents);
    }

    #[test]
    fn a_saved_page_is_written_only_when_it_is_one_and_an_older_file_reads_as_no_page() {
        let page = SavedAgent { agent: "Codex".to_string(), chat: true, page: true, ..SavedAgent::default() };
        let written = serde_json::to_string(&page).unwrap();
        assert!(written.contains("\"page\":true"), "{written}");
        assert_eq!(serde_json::from_str::<SavedAgent>(&written).unwrap(), page);
        let plain = serde_json::to_string(&SavedAgent { page: false, ..page.clone() }).unwrap();
        assert!(!plain.contains("\"page\""), "a Thread that is no page writes no key: {plain}");
        assert!(!serde_json::from_str::<SavedAgent>(&plain).unwrap().page, "a file written before the page was saved reads as no page");
    }

    #[test]
    fn a_cold_page_is_written_only_when_it_is_one_and_a_page_with_no_line_is_a_bare_page() {
        let cold = SavedAgent { chat: true, page: true, cold: true, ..SavedAgent::default() };
        let written = serde_json::to_string(&cold).unwrap();
        assert!(written.contains("\"cold\":true"), "{written}");
        assert_eq!(serde_json::from_str::<SavedAgent>(&written).unwrap(), cold);
        assert!(!serde_json::to_string(&SavedAgent { cold: false, ..cold.clone() }).unwrap().contains("\"cold\""), "a page that is not cold writes no key");
        assert!(!serde_json::from_str::<SavedAgent>(r#"{"agent":"Agent","chat":true,"page":true}"#).unwrap().cold, "a file written before the cold page was saved reads as not cold");
        assert!(cold.is_bare_page() && SavedAgent { cold: false, ..cold.clone() }.is_bare_page(), "no line to begin from: the page has no agent under it, cold or not");
        let over_a_thread = SavedAgent { command: Some("acp --name \"Alpha\"".to_string()), ..cold.clone() };
        assert!(!over_a_thread.is_bare_page(), "a page over a Thread of an agent is not bare");
        assert!(!SavedAgent { page: false, ..cold }.is_bare_page(), "and a Thread with no line that is no page is no page");
    }

    #[test]
    fn a_turn_that_was_running_is_written_only_when_it_was_and_an_older_file_reads_as_none() {
        // The text of a Thread as a build before this one wrote it: no `in_turn`.
        let old = r#"{"agent":"Codex","session":"sess-1","chat":true,"seen_at":1760000000}"#;
        let read: SavedAgent = serde_json::from_str(old).expect("an older Thread loads");
        assert!(!read.in_turn, "a Thread that an older build saved was not known to be in a turn");
        let in_turn = SavedAgent { agent: "Codex".to_string(), chat: true, in_turn: true, ..SavedAgent::default() };
        let written = serde_json::to_string(&in_turn).unwrap();
        assert!(written.contains("\"in_turn\":true"), "{written}");
        assert_eq!(serde_json::from_str::<SavedAgent>(&written).unwrap(), in_turn);
        let rest = serde_json::to_string(&SavedAgent { in_turn: false, ..in_turn.clone() }).unwrap();
        assert!(!rest.contains("in_turn"), "a Thread at rest writes no key: {rest}");
        // A build that does not know the key leaves it where it is: the layout is read, the word is let go of.
        assert_eq!(serde_json::from_str::<SavedAgent>(r#"{"agent":"Codex","chat":true,"in_turn":true,"newer":1}"#).unwrap().agent, "Codex");
    }

    #[test]
    fn a_thread_nobody_spoke_in_is_written_as_such_and_an_older_file_reads_as_spoken() {
        // The text of a Thread as a build before this one wrote it: no `spoken`, and it must read as a Thread that was spoken to, so that nothing old is read differently.
        let old = r#"{"agent":"Claude Code","session":"sess-1","chat":true,"seen_at":1760000000}"#;
        assert!(serde_json::from_str::<SavedAgent>(old).expect("an older Thread loads").spoken, "no word is the same as spoken");
        assert!(SavedAgent::default().spoken, "a record that nobody filled says spoken as well");
        let silent = SavedAgent { agent: "Claude Code".to_string(), chat: true, session: Some("sess-1".to_string()), spoken: false, ..SavedAgent::default() };
        let written = serde_json::to_string(&silent).unwrap();
        assert!(written.contains("\"spoken\":false"), "{written}");
        assert_eq!(serde_json::from_str::<SavedAgent>(&written).unwrap(), silent);
        let said = serde_json::to_string(&SavedAgent { spoken: true, ..silent.clone() }).unwrap();
        assert!(!said.contains("spoken"), "a Thread that was spoken to writes no key: {said}");
        assert!(serde_json::from_str::<SavedAgent>(&said).unwrap().spoken);
        // Inside a layout, an entry without the key reads as spoken too, and one with it reads as it says.
        let layout = r#"{"server_id":7,"active":0,"tabs":[{"root":{"leaf":{"pane":1,"cwd":"/tmp"}},"focused":1,
            "agents":{"1":{"agent":"Codex","chat":true,"session":"s-1"},"2":{"agent":"Codex","chat":true,"session":"s-2","spoken":false}}}]}"#;
        let state: State = serde_json::from_str(layout).expect("a layout with both loads");
        assert!(state.tabs[0].agents[&1].spoken && !state.tabs[0].agents[&2].spoken);
    }
}

#[cfg(test)]
mod link_tests;

#[cfg(test)]
mod data_dir_tests;

#[cfg(test)]
mod check_updates_tests;

#[cfg(test)]
mod download_updates_tests;
#[cfg(test)]
mod agent_update_return_tests;

#[cfg(test)]
mod wheel_tests;

#[cfg(test)]
mod swap_tests;

#[cfg(test)]
mod access_tests;

#[cfg(test)]
mod reference_tests;
#[cfg(test)]
mod handoff_once_tests;

#[cfg(test)]
mod cap_words_tests;

#[cfg(test)]
mod secure_input_tests;

#[cfg(test)]
mod helper_words_tests;

#[cfg(test)]
mod project_lock_state_tests;

#[cfg(test)]
mod past_fold_state_tests;

#[cfg(test)]
mod new_tab_tests;

#[cfg(test)]
mod thread_calls_tests;

#[cfg(test)]
mod switch_carries_tests;

#[cfg(test)]
mod search_threads_tests;
#[cfg(test)]
mod retry_turns_tests;
#[cfg(test)]
mod thread_sleep_tests;
#[cfg(test)]
mod thread_ci_lines_tests;
#[cfg(test)]
mod keep_awake_tests;
#[cfg(test)]
mod language_tests;
// Agent profiles, `[[profile]]` (build150, t2).
mod profile;
pub use profile::ProfileConfig;
// The limits of a profile's words are read by the settings card, which a headless build has not.
#[allow(unused_imports)]
pub use profile::{MOST_PROFILES, MOST_PROFILE_NAME, MOST_PROFILE_WHEN, MOST_PROFILE_WORD};
#[cfg(test)]
mod profile_tests;
// The words that dictation heard and the words to type in their place, `[[voice_term]]`: for one project or for all of them.
pub mod voice_terms;
pub use voice_terms::VoiceTerm;
#[cfg(test)]
mod voice_terms_tests;
#[cfg(test)]
mod voice_terms_file_tests;
// What a new Thread of each agent starts with, `[agent_start.NAME]` (the page of one agent).
mod agent_start;
pub use agent_start::{AgentStart, OpenIn, StartWord, route_for_line, route_word};
#[allow(unused_imports)]
pub use agent_start::card_of_line;
#[cfg(test)]
mod agent_start_tests;
// Where each agent opens when a door names no form, `[agent_start.NAME] open_in`.
#[cfg(test)]
mod agent_start_open_in_tests;
// Which way an agent that has two is reached by, `[agent_route]`: the file, the environment's word before it, and ACP when neither says.
#[cfg(test)]
mod agent_route_tests;
#[cfg(test)]
mod agent_start_route_tests;
pub mod project;
// The editor that a kind of file opens in, `[editor_kinds]` (Settings, Projects, `Editor for a kind of file`).
mod editor_kinds;
pub use editor_kinds::EditorKinds;

#[cfg(test)]
mod project_tests;
#[cfg(test)]
mod project_clean_tests;
#[cfg(test)]
mod project_file_order_tests;
#[cfg(all(test, windows))]
mod project_case_tests;

#[cfg(any(test, test_support))]
mod keys_tests;

#[cfg(test)]
mod disk_failure_tests;

#[cfg(test)]
mod two_writers_tests;

#[cfg(test)]
mod killed_layout_tests;

#[cfg(test)]
mod bad_value_tests;

// `only_if` and `about` of an Automation: the free check that is asked before a run, and the line of what it is for.
#[cfg(test)]
mod schedule_check_tests;

/// Whether the file was read to its end, for what must not act on defaults that a half-typed file gives (b4838).
#[cfg(test)]
mod half_typed_tests;

#[cfg(test)]
mod restore_deep_tests;

// The named layouts of a project in the layout file: what comes back, what is left out, and what a save of another window leaves.
#[cfg(test)]
mod layouts_kept_tests;

// The keys of the pack "agents you can name and hear" (build105): what an empty file says, what the file's words give, the line of the
// template and the row of the reference for each.
#[cfg(test)]
mod agents_told_tests;
// The keys of the pack "the rail and the tabs" (build117): the default, the template's line, the reference's row and the pick of each.
#[cfg(test)]
mod rex_rail_tests;
// The key `thread_background` (`design30_thread_glyph_field`): the default, the template's line, the reference's row and the pick.
#[cfg(test)]
mod thread_background_tests;
// The key `client_prompt` (b1544): the default, the template's line, the reference's row and the pick.
#[cfg(test)]
mod client_prompt_tests;
// What a Tab keeps of the panel at the right is written little and read leniently (`build100_g3`, t1 and t2).
#[cfg(test)]
mod panel_state_tests;
// The colour a person gave each project is written as the folder and the colour's word and read leniently (`build100_g3`, t3).
#[cfg(test)]
mod project_colour_state_tests;
// A folder of the layout on a mount that does not answer stays as it was saved, and holds no start of the window.
#[cfg(test)]
mod saved_folders_stuck_tests;
#[cfg(test)]
mod cell_tests;

#[cfg(test)]
mod pane_room_tests;

#[cfg(test)]
mod padding_xy_tests;

#[cfg(test)]
mod lens_doors_tests;

#[cfg(test)]
mod scrollbar_tests;

// The key `app_links` and the kinds of link that are trusted (build186, l1).
#[cfg(test)]
mod app_links_tests;
// The editor that a door started last, in the layout file, and the key `editor` with `auto` (build261).
#[cfg(test)]
mod last_editor_tests;
// The key `cursor_trail`: a cursor that jumped leaves a short trail (build186, l3).
#[cfg(test)]
mod cursor_trail_tests;

// The keys of the look of a pane's ground and selection (build108): what an empty file says, what the file's words give, the mistakes and the template.
#[cfg(test)]
mod ground_tests;
// The key `font.style`: a face of the family by its name (b3494).
#[cfg(test)]
mod font_style_tests;
#[cfg(test)]
mod theme_pair_tests;
#[cfg(test)]
mod terminal_command_tests;
#[cfg(test)]
mod this_mac_name_tests;
#[cfg(test)]
mod browser_path_tests;
#[cfg(test)]
mod pane_style_tests;
#[cfg(test)]
mod pane_head_tests;
#[cfg(test)]
mod rex_text_keys_tests;

// The keys of the pack "panes: focus and fade" (build107): what an empty file says, what the file's words give, the line of the template and the
// row of the reference for each.
#[cfg(test)]
mod pane_keys_tests;

// How the panes, the line round the pane in front and the list of tabs move: Snappy, Natural or not at all (`animation_style`).
mod animation_style;
pub use animation_style::AnimationStyle;

// Which artwork of the app's icon the Dock shows: the Mac's own look, the light one or the dark one (`app_icon_art`).
mod app_icon_art;
pub use app_icon_art::AppIconArt;

// What the file may say of how a pane looks when it is not in front, and of the line round the pane that is (build107, t2 and t3).
mod pane_look;
pub use pane_look::{FADE_DEFAULT, FadeInactive, FocusBorderAnimation, FocusBorderColor, FocusBorderStrength, LINE_OPACITY_DEFAULT};
// What the settings page and the window read: the headless server has neither (the tests read the two functions).
#[allow(unused_imports)]
pub use pane_look::{fade_amount_of, fade_step, line_opacity_of, line_opacity_step};
#[allow(unused_imports)]
pub use pane_look::{FADE_STEPS, FADE_WORDS};

// The two keys of Secure Keyboard Entry as the one choice that the Terminal page draws.
mod secure_keyboard;
#[allow(unused_imports)]
pub use secure_keyboard::SecureKeyboard;

// What the panes of a tab stand on, and how a sheet draws its lines (b3440).
mod pane_sheet;
pub use pane_sheet::{PaneSurface, SheetLineTone, SheetLines};

// A layout that does not agree with itself, or that was cut short, put right as it is read (b490, build107 t5).
pub mod mend;
#[cfg(test)]
mod mend_tests;
// What a window says when its layout file could not be read at all.
#[cfg(test)]
mod unread_tests;
#[cfg(test)]
mod mend_replaced_tests;

#[cfg(test)]
mod extended_palette_tests;
#[cfg(test)]
mod sidebar_swipe_tests;

// The notification grid: how each state of an agent is told, one switch for each way (`build106`, joined on main).
pub mod grid;

#[cfg(test)]
mod grid_tests;

#[cfg(test)]
mod dock_number_tests;

#[cfg(test)]
mod interface_style_tests;

// The glass under each pane (the switch `pane_glass`): off unless the file says on.
#[cfg(test)]
mod pane_glass_tests;

#[cfg(test)]
mod tabs_hide_tests;

#[cfg(test)]
mod eye_group_tests;
#[cfg(test)]
mod list_rows_tests;

#[cfg(test)]
mod model_stars_tests;

#[cfg(test)]
mod limit_go_on_tests;

// `fence_agents`: OpenCode, omp and Pi start inside a fence on a Mac only where the person turned it on (b1702).
#[cfg(test)]
mod fence_agents_tests;

#[cfg(test)]
mod file_icons_tests;

// Key modes, `[[key_mode]]` (build184, k2): a named set of keys that is on for a while. The words only; `keymap::modes` is what judges them.
pub mod key_modes;

// Keys that run a program of the person's own, `[[key_run]]` (build184, k3). The words only; `keymap::scripts` is what judges them.
pub mod key_runs;

#[cfg(test)]
mod key_runs_tests;

// Keys that run several commands one after another, `[[key_commands]]` (b3659). The words only; `keymap::run_commands` is what judges them.
pub mod key_commands;

#[cfg(test)]
mod key_commands_tests;

// `tabs_side` (build187, b673): the edge the list of the vertical tabs stands at, and the width each edge keeps.
#[cfg(test)]
mod tabs_side_tests;

// `[orchestration] helpers_open` (design38_helpers_fold): where a helper opens, in a tab of its own under its Manager's row or beside the Manager.
#[cfg(test)]
mod helpers_open_tests;

#[cfg(test)]
mod windows_roots_tests;

// The template as Windows gets it (`build208_win_words_and_dead_rows`, w4): the keys that only a Mac has left out, and the words of a Mac said as Windows says them.
mod windows_template;

#[cfg(test)]
mod windows_template_tests;

// Every key of `Config` is read by something outside the config, or is listed there with the reason it is only read and ignored.
#[cfg(test)]
mod readers_tests;

// The example line of the template for a key with a default is that default: taking the comment off it changes nothing.
#[cfg(test)]
mod template_example_tests;

// The two lines of the file of Windows that name the family of the panes (b4257).
#[cfg(test)]
mod template_family_tests;

// `chrome`: what the window's top row does in every layout, and the older key `chrome_when_list_away` that is still read.
#[cfg(test)]
mod chrome_shows_tests;

// What a person's own window has until the file says: the list of tabs and the Glass look (his A979c, A979e), with the buttons of A960.
#[cfg(test)]
mod default_look_tests;

// What a person's own window has until the file says for the list of what goes on: what needs the person first, with every process of a tab shown (his b4160).
#[cfg(test)]
mod activity_default_tests;

// The card of `Ask on the side` as the person put it (`side_card`, build279): one record in the layout, none where it was never taken.
#[cfg(test)]
mod side_card_state_tests;

// The order of the Computers (`machine_order`): read forgivingly, written as one key, and the tables of the file never moved.
#[cfg(test)]
mod machine_order_tests;

// The computers over ssh that the list of the tabs names (`computers_shown`): read forgivingly, and written as the one key.
#[cfg(test)]
mod computers_shown_tests;

// The words that send what was dictated (`voice.send_words`): read forgivingly, tidied, and written as the one key.
#[cfg(test)]
mod voice_send_words_tests;

/// The voice that reads a reply: its two keys, read and written.
#[cfg(test)]
mod voice_speech_tests;

/// How the wave button begins a conversation (`voice.call_mode`): hands-free until the file or a choice says hold, kept when wrong, written in place.
#[cfg(test)]
mod call_mode_tests;

/// A choice of that way over a file that holds a word that is no way: written in place, the file read whole after it, the rest of it as it was.
#[cfg(test)]
mod call_mode_recovery_tests;

/// The recognizer that hears the person (`voice.recognizer`): the key read, kept when it is wrong, and written in place.
#[cfg(test)]
mod voice_recognizer_tests;

// A home with Cyrillic letters, an apostrophe, an ampersand and a space in its name: the settings, the layout, the log and the socket of the server in it (Windows).
#[cfg(all(test, windows))]
mod odd_home_tests;

// The program that shows the settings file on Windows, and the name of the file as the one argument that it is given, whatever letters the name has.
#[cfg(all(test, windows))]
mod open_settings_on_windows_tests;

// The key `cursor_glow`: a soft light behind the cursor and a flash of it when the keyboard comes to a pane (b2511).
#[cfg(test)]
mod cursor_glow_tests;
// The key `cursor_glide`: a cursor that moves goes from its cell to the next in a smooth move.
#[cfg(test)]
mod cursor_glide_tests;
// A path with the backslashes of Windows in a string in double quotes, told as what it is and at its backslash (b2462): the words are TOML's on every system, and so is the test.
#[cfg(test)]
mod backslash_words_tests;

// The three keys that work from any program at the start: a PC has none until one switch of the Shortcuts page sets them, every other system has them (b1929).
#[cfg(test)]
mod pc_keys_tests;
// The tone of the Sound cells in a Focus of the Mac (`notifications.focus_mute`, b2336).
#[cfg(test)]
mod focus_mute_tests;
// The key `web_links`: where a web link that a click opens in a pane goes (the browser of the system, or a tab of Cursio's Browser).
#[cfg(test)]
mod web_links_tests;
// `text_contrast` (b2025): how far the words of the window stand from what is behind them.
#[cfg(test)]
mod text_contrast_tests;
// `tint_with_theme` (b3480): whether the colours of the look are on the surfaces of the window itself.
#[cfg(test)]
mod tint_with_theme_tests;
// `font_smoothing` (b2899): how a Mac draws pale text on a dark ground.
#[cfg(test)]
mod font_smoothing_tests;

// `notifications.sound_volume` (b2025): how loud the tones of the Sound cells are.
#[cfg(test)]
mod sound_volume_tests;

// `default_profile`: the profile that a New Thread starts with, and the key that the row of Settings, Agents writes and takes out.
#[cfg(test)]
mod default_profile_tests;
// The capture of the window in front, `[capture]` (b2604): off until a person switches it on, a key of its own, and the words of the template and of the reference.
#[cfg(test)]
mod capture_tests;
// The key `max_working_threads`: how many Threads may work at once on this computer; no limit until a person sets one.
#[cfg(test)]
mod work_limit_tests;
// The key `task_budget`: what a Task may cost, in dollars, before its agent is stopped; no budget until a person sets one.
#[cfg(test)]
mod task_budget_tests;
// `send_with` and `send_while_working`: which key sends a message from a Thread's field, and what it does while the agent works.
#[cfg(test)]
mod send_keys_tests;

// `thread_width` and `wrap_code`: how wide the column of a Thread is, and whether long lines of code wrap.
#[cfg(test)]
mod thread_width_tests;

// `hide_calls`: which calls a Thread leaves out of its rows.
#[cfg(test)]
mod hide_calls_tests;

// `[orchestration] helpers_close`: how long the tab of a helper that has finished stays before the window closes it.
#[cfg(test)]
mod helpers_close_tests;
// `custom_instructions` (b2751): the person's own text for every agent, cut at 4,000 letters where it is used.
#[cfg(test)]
mod custom_instructions_tests;

// `draw_visuals`: a reply draws its visuals only when the person turned them on.
#[cfg(test)]
mod draw_visuals_tests;

// `thinking_summaries`: a Thread of Claude Code asks for summaries of its thoughts only when the person turned the switch on.
#[cfg(test)]
mod thinking_summaries_tests;

// `agents_may_switch_mode`: a request to go into Plan mode is answered for the person only when the switch was turned on.
#[cfg(test)]
mod agents_may_switch_mode_tests;

// The key `thread_background` when it names a scene that a plugin gives: read as it stands, kept as written, and any other word a fault of that key alone (b2695).
#[cfg(test)]
mod thread_background_scene_tests;

// A project's own scene (A1145): `thread_background` in `[projects."FOLDER"]`, what a folder under it sees, what is told of a word that is no background, and the pick for one project and its reset.
#[cfg(test)]
mod project_scene_tests;

// `strip_at`: which edge of the window the strip of the horizontal tabs stands at, the one choice of the place of the tabs, and what the hide key reads with the strip (the owner's A1039f).
#[cfg(test)]
mod strip_at_tests;

// The window that follows the list's width (his A1046a) and the Computers that are listed only while they are online (his A1046c); the word `hidden` of `tabs_hide` (his A1046b) is
// read in `tabs_hide_tests`.
#[cfg(test)]
mod rex_shape_choices_tests;

// `[menubar] dock` (the Dock icon) and the one word of the row `Show app icon` that it and `icon` come to (his A1065a, b3176).
#[cfg(test)]
mod app_icon_tests;

// `language`: English unless the file asks for Russian or `auto` (his A1062).
#[cfg(test)]
mod language_default_tests;
// `[agent_menu]`: which agents the + menu lists, and in what order (the page of one agent writes it).
mod agent_menu;
pub use agent_menu::AgentMenu;
#[cfg(test)]
mod agent_menu_tests;
// What the list of models leaves out (`[model_hidden]`): read by the agent's key, tidied as the stars are, written by one pick, and told in the template and the reference.
#[cfg(test)]
mod model_hidden_tests;
// The program of a built-in agent and its flags (`[agent_program]`): read by the agent's key, tidied as the file is read, written by one pick, and told in the template and the reference.
#[cfg(test)]
mod agent_program_tests;
// The commands of a Worktree that is made or taken away (`worktree_made_command`, `worktree_removed_command`): read, tidied, written by one pick, and told in the template and the reference.
#[cfg(test)]
mod worktree_commands_tests;
// The keys of the pack `pack_wv_set_links` (2026-11-22), a file of tests for each: what the key reads, settles, writes and says in `docs/REFERENCE.md`.
// `worktree_branch_prefix`: what the branch of a new Task begins with.
#[cfg(test)]
mod branch_prefix_tests;
// `browser_search`: the engine that the address field of the Browser searches with.
#[cfg(test)]
mod browser_search_tests;
// `browser_zoom`: how far a page of the Browser is zoomed when it opens.
#[cfg(test)]
mod browser_zoom_tests;
// `show_ignored_files`: whether the Files panel lists what git leaves out.
#[cfg(test)]
mod show_ignored_tests;
// `merge_drop_agent_line`: whether a merge leaves the lines that name an agent as a co-author out of its message.
#[cfg(test)]
mod merge_line_tests;
// A computer that is called by another name keeps the layout it had: the file that is named after it moves with the name.
#[cfg(test)]
mod rename_state_tests;
// `notifications.working_tone` and the three like it: which of the eight sounds each state plays (b3507).
#[cfg(test)]
mod tone_picks_tests;
// `chain_hints` (b3178): the card that lists what the next key does, on unless the file says `false`; the key, what Settings writes, the template and the reference.
#[cfg(test)]
mod chain_hints_tests;
// `scratch_threads`: a Thread that is started where no project is works in a folder of its own, the one word that the file has for it and the one line of the template and the reference.
#[cfg(test)]
mod scratch_threads_tests;

// `list_sort`: how the tabs of the list at the side are put in order, the one word that the file has for it, its line in the template and the reference.
#[cfg(test)]
mod list_sort_tests;

// `list_sections`: the sections of the list at the side as the layout keeps them, and how a layout written by hand is read.
#[cfg(test)]
mod list_sections_tests;
// `diff_colours`: the colours that a change is drawn in, standard unless the file says another word.
#[cfg(test)]
mod diff_colours_tests;

// `glass_amount`: how much of the desktop shows through the Glass, nothing unless the file says a number of steps.
#[cfg(test)]
mod glass_amount_tests;

// `font.thin`: the text drawn lighter than its weight, off unless the file says light or strong.
#[cfg(test)]
mod thin_tests;

// `hide_private`: an email address and a model of the person's own hidden for a screen share, off unless the file says true.
#[cfg(test)]
mod hide_private_tests;

// `font.code_family` and `font.code_size`: the family and the size of code, a diff and a preview, the panes' family and what they always were unless the file says otherwise.
#[cfg(test)]
mod code_font_tests;

// `ui_font`: the family of the words of the window, the system's own unless the file names one.
#[cfg(test)]
mod ui_font_tests;

// `list_buttons`: the order of the buttons in the head and in the foot of the list, standard unless the file says reversed.
#[cfg(test)]
mod list_buttons_tests;
// `ssh_agent` and `ssh_agent_path` (his A1065, b3513): which agent ssh asks for keys.
#[cfg(test)]
mod ssh_agent_keys_tests;

// `computer_icons` (his A1065, b3510): the picture of each computer.
#[cfg(test)]
mod computer_looks_keys_tests;
// `thread_calls = "diff-focus"` and `"detailed"`, the two ways of setting the calls that Cursor has beside the two that were (b3269).
#[cfg(test)]
mod thread_density_tests;
// `thread_calls` as the one choice of what a Thread shows (his A1163d): the words `quiet`, `no-thinking` and `answers`, the older keys beside them, and what a press writes.
#[cfg(test)]
mod thread_shows_tests;

// `palette_keeps_text` (b3632): the palette that opens with the words of the last time, off unless the file says `true`; the key, what Settings writes, the template and the reference.
#[cfg(test)]
mod palette_keeps_text_tests;

// `palette_panes`: the palette that lists the panes of a tab that has several, off unless the file says `true`; the key, what Settings writes, the template and the reference.
#[cfg(test)]
mod palette_panes_tests;

// `install_updates` (b3517): the update that goes by itself, on unless the file says `false`; the key, what Settings writes, the template and the reference.
#[cfg(test)]
mod install_updates_tests;
// `trackpad_gestures`: one switch over the pinch of a pane and the swipe of the tab list (b3489).
#[cfg(test)]
mod trackpad_gestures_tests;
// `show_window_on_launch`: whether the window is put on the screen when Cursio starts (b3493).
#[cfg(test)]
mod show_window_on_launch_tests;
// `log_level`: what the libraries under the window say, kept in the window's log from a level on (b3638).
#[cfg(test)]
mod log_level_tests;

// `sidebar_text_size` (his A1065, b3485): how big the text of the sidebar's rows is, the system's size until the file says a number.
#[cfg(test)]
mod sidebar_text_tests;
// `tabs_wheel`: the switch that makes the wheel over the list of the tabs walk them (b1850, B3).
#[cfg(test)]
mod tabs_wheel_tests;

// `tab_status` (b3179): whether a tab draws the mark of how its agent stands, on unless the file says `false`.
#[cfg(test)]
mod tab_status_tests;
// `TabSays`: the one choice of the dot and the words on a tab, read from the two keys and written back to both.
#[cfg(test)]
mod tab_says_tests;
// `tab_icon_tint` (b3324): which colour the pictures on the tab icons are drawn in, off unless the file says `accent` or `terminal`.
#[cfg(test)]
mod tab_icon_tint_tests;
// `shell_icons = "ink"` (b3482): the fourth word of the shell icons, the picture of a program in the text colour of the Terminal.
#[cfg(test)]
mod shell_icon_theme_tests;
// `tab_icon_count` (b3483): how many pane icons a tab shows at the most, three unless the file says a number from one to five.
#[cfg(test)]
mod tab_icon_count_tests;

// `focus_border_sheen` (b3448): the rim light of the line round the pane in front, off unless the file says true.
#[cfg(test)]
mod focus_sheen_keys_tests;

// `pane_buttons_at_rest` (b3452): the tools of a pane's head kept in sight, faint, off unless the file says true.
#[cfg(test)]
mod pane_buttons_rest_keys_tests;

// `queue_send_now`: what Send now on a message that waits does while the agent works, a stop and a send unless the file says steer.
#[cfg(test)]
mod queue_send_tests;

// `focus_border` and `focus_border_opacity`: the line round the pane in front may be turned off and drawn with less of its colour.
#[cfg(test)]
mod focus_line_tests;

// `animation_style`: Snappy, Natural or Off for the panes, the line round the pane in front and the list of tabs.
#[cfg(test)]
mod animation_style_tests;

// `app_icon_art`: the artwork of the app's icon, Automatic, Light or Dark.
#[cfg(test)]
mod app_icon_art_tests;

// `suggest_next`: whether the empty field of a Thread offers the grey prediction of the next message.
#[cfg(test)]
mod suggest_next_tests;

// `sticky_prompt`, `sticky_todos`: which of the two cards at the top of a Thread stick while an answer is read.
#[cfg(test)]
mod sticky_cards_tests;

// `computer_card`: whether a Thread shows the card of the windows that the agent looks at while it works with a computer.
#[cfg(test)]
mod computer_card_tests;

// `spell_check`: whether the field of a Thread underlines the words that the system's dictionary calls wrong.
#[cfg(test)]
mod spell_check_tests;

// `thread_text`: how big the agent's words are in a Thread, apart from the window.
#[cfg(test)]
mod thread_text_tests;

// `project_order`: which of the projects the tab list stands first.
#[cfg(test)]
mod project_order_tests;

// `ask_words_of` and the picks of the words of the commit and pull request asks (`[prompts]`).
#[cfg(test)]
mod ask_words_tests;

// `cursor_trail_style`: the named looks of the cursor's trail, read, written and carried by the template and the reference.
#[cfg(test)]
mod trail_style_tests;

// `bold_italic`: which of the bold and italic faces a pane draws a program's text in.
#[cfg(test)]
mod bold_italic_tests;

// `tab_words` (his A1065, b3317 and b3318): the words that the tabs say, the word of how an agent stands and the line it waits with.
#[cfg(test)]
mod tab_words_keys_tests;

// `show_tips` (his A1065, b3395): the quiet line of tips under the field of the empty Thread, on unless the file says `false`; the key, what Settings writes, the template and the reference.
#[cfg(test)]
mod show_tips_tests;

// The table `[editor_kinds]` (pack_wv_set_rest_a, item 4): the editor that a kind of file opens in; the default, what the file's words give, a bad word, the pick, the template's line and the reference's row.
#[cfg(test)]
mod editor_kinds_tests;

// What a person says OF a project (pack_wv_set_rest_a, items 2 and 3): its name, its logo, whether it is taken out of the lists; read, told when wrong, written and taken out again.
#[cfg(test)]
mod project_about_tests;

// `pane_surface`, `sheet_lines` and `sheet_line_tone` (b3440): the panes as cards or on one sheet cut by lines, how far the lines go and which way they are pushed.
#[cfg(test)]
mod pane_sheet_tests;
// `terminal.recent_paths`: whether Insert recent path... lists the paths of the commands that were run, read, written and carried by the template and the reference.
#[cfg(test)]
mod recent_paths_tests;
// `terminal.pane_tape`: whether the session server keeps a tape of each pane that an agent is in, read, written and carried by the template and the reference.
#[cfg(test)]
mod pane_tape_tests;

// `closed_tab_keep_secs`: how long the programs of a closed tab stay alive for `Reopen Closed Tab`, read, held to a day, and carried by the template and the reference.
#[cfg(test)]
mod closed_tab_keep_tests;

// `terminal.resize_anchors_bottom`, `resize_slides_rows` and `resize_rewrap`: what a pane does while its size is dragged, read, written and carried by the template and the reference.
#[cfg(test)]
mod resize_tests;

// `terminal.display_p3` (b3498): the window drawn in the screen's own gamut, on unless the file says `false`; the key, the template and what a word instead of a yes or a no does.
#[cfg(test)]
mod display_p3_tests;

// `terminal.extended_palette_dark` and `extended_palette_light` (b3499): the extended palette for one family of looks, left to `extended_palette` where the file does not say it.
#[cfg(test)]
mod extended_palette_family_tests;

// `terminal.smooth_resize` (b3500): a program told the size of its pane once the size has stood still, off unless the file says `true`; the key, the template and what a word instead of a yes or a no does.
#[cfg(test)]
mod smooth_resize_tests;


// `terminal.grid_anchor` (b3505, experimental): where the spare height of a pane goes, `top` unless the file says `bottom`; the key, its words, the template and what a word that is neither does.
#[cfg(test)]
mod grid_anchor_tests;
// `show_status_bar` (his A1065, b3559): the status bar of the Thread (where it works and where it runs), on unless the file says `false`; the key, what Settings writes, the template and the reference.
#[cfg(test)]
mod show_status_bar_tests;

// `terminal.alt_click_moves_cursor` (b3631): an Option-click at a prompt moves the cursor of the line, on unless the file says `false`; the key, the template and what a word instead of a yes or a no does.
#[cfg(test)]
mod alt_click_moves_cursor_tests;

// `put_away_at` (b4149): which corner of the panes the strip of the windows that are put away stands in, the foot at the left unless the file says another of the four words; the key, its words, what Settings writes, the template and the reference.
#[cfg(test)]
mod put_away_at_tests;

// `nav_buttons` (b4145): whether the capsule of Back and Forward is drawn, off unless the file says `true`; the key, what Settings and the palette write, the template and the reference.
#[cfg(test)]
mod nav_buttons_tests;

// The computers over ssh that were disconnected (`computers_disconnected`, b4147): read forgivingly, tidied, written as the one key, and followed by a computer's removal and its new name.
#[cfg(test)]
mod computers_disconnected_tests;

// The names that a file lists once (`font.fallback`, `acp_agents`, `own_screen_agents`, `tsp_agents`) are told apart by `fold::lower`: a letter written as itself and as a letter and its mark apart is one letter.
#[cfg(test)]
mod names_folded_tests;

// The quick terminal (`[quick_terminal]`): off until it is turned on, no key until one is set, its display, edge and percents, and what Settings writes for each.
#[cfg(test)]
mod quick_terminal_tests;

// `font.stroke_weight` (his A1163d): the one word of how thick the strokes are, the older `weight`, `thicken` and `thin` read as they were while it is not said, and what a press writes and takes out.
#[cfg(test)]
mod stroke_weight_tests;

// What the program that opens a file leaves of itself when it has ended (`open_with`): not a dead entry in the system's list.
#[cfg(all(test, unix))]
mod open_with_left_alone_tests;
