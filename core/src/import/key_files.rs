//! Where the keys of another terminal are kept, and the one door that reads them: `read_keys` opens a file and hands its text to the reader of that
//! terminal (`tmux`, `zellij`, `kitty`, `herdr`, and the `keys` function of `wezterm`, `alacritty`, `ghostty` and `plist` for iTerm2). The readers are
//! pure functions of text; this is the only part that touches the disk, and it only reads.
//!
//! The four that came first to `Source` (Ghostty, WezTerm, iTerm2, Alacritty) have a look to bring as well, and their places are `Source::places`. The
//! four that are here only for their keys (tmux, zellij, kitty, herdr) are not a `Source`: Cursio brings no look from them.

use super::keys::KeyRead;
use super::{AppData, Source, alacritty, ghostty, herdr, kitty, plist, read_text, tmux, wezterm, zellij};
use std::path::{Path, PathBuf};

/// The terminals and multiplexers whose keys can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySource {
    Tmux,
    Zellij,
    Kitty,
    Herdr,
    WezTerm,
    Alacritty,
    Ghostty,
    Iterm,
}

impl KeySource {
    /// In the order a person is told of them.
    pub const ALL: [KeySource; 8] = [
        KeySource::Tmux,
        KeySource::Zellij,
        KeySource::Kitty,
        KeySource::Herdr,
        KeySource::WezTerm,
        KeySource::Alacritty,
        KeySource::Ghostty,
        KeySource::Iterm,
    ];

    /// What `--from` says.
    pub fn word(self) -> &'static str {
        match self {
            KeySource::Tmux => "tmux",
            KeySource::Zellij => "zellij",
            KeySource::Kitty => "kitty",
            KeySource::Herdr => "herdr",
            KeySource::WezTerm => "wezterm",
            KeySource::Alacritty => "alacritty",
            KeySource::Ghostty => "ghostty",
            KeySource::Iterm => "iterm",
        }
    }

    /// What the sheet and the command line call it.
    pub fn title(self) -> &'static str {
        match self {
            KeySource::Tmux => "tmux",
            KeySource::Zellij => "zellij",
            KeySource::Kitty => "kitty",
            KeySource::Herdr => "Herdr",
            KeySource::WezTerm => "WezTerm",
            KeySource::Alacritty => "Alacritty",
            KeySource::Ghostty => "Ghostty",
            KeySource::Iterm => "iTerm2",
        }
    }

    pub fn from_word(word: &str) -> Option<KeySource> {
        match word.trim().to_ascii_lowercase().as_str() {
            "tmux" => Some(KeySource::Tmux),
            "zellij" => Some(KeySource::Zellij),
            "kitty" => Some(KeySource::Kitty),
            "herdr" => Some(KeySource::Herdr),
            "wezterm" => Some(KeySource::WezTerm),
            "alacritty" => Some(KeySource::Alacritty),
            "ghostty" => Some(KeySource::Ghostty),
            "iterm" | "iterm2" => Some(KeySource::Iterm),
            _ => None,
        }
    }

    /// The `Source` that has the same file, where it has a look to bring as well.
    pub fn source(self) -> Option<Source> {
        match self {
            KeySource::WezTerm => Some(Source::WezTerm),
            KeySource::Alacritty => Some(Source::Alacritty),
            KeySource::Ghostty => Some(Source::Ghostty),
            KeySource::Iterm => Some(Source::Iterm),
            _ => None,
        }
    }

    /// Where its keys are kept, in the order they are looked for, with the folders of the app data of a Windows account given (`AppData::here`), as `Source::places_with` has them.
    pub fn places_with(self, home: &Path, xdg: Option<&Path>, app_data: &AppData) -> Vec<PathBuf> {
        let config = xdg.map_or_else(|| home.join(".config"), Path::to_path_buf);
        match self {
            KeySource::Tmux => vec![home.join(".tmux.conf"), config.join("tmux").join("tmux.conf")],
            KeySource::Zellij => vec![config.join("zellij").join("config.kdl")],
            KeySource::Kitty => vec![config.join("kitty").join("kitty.conf"), home.join("Library").join("Preferences").join("kitty").join("kitty.conf")],
            KeySource::Herdr => vec![config.join("herdr").join("config.toml")],
            other => other.source().map(|source| source.places_with(home, xdg, app_data)).unwrap_or_default(),
        }
    }
}

/// A terminal that left keys on this computer, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyFound {
    pub source: KeySource,
    pub path: PathBuf,
}

/// Which terminals left a file of keys under `home` (or in the app data of a Windows account, `app_data`), by whether it is there: nothing is opened or read.
pub fn keys_found_with(home: &Path, xdg: Option<&Path>, app_data: &AppData) -> Vec<KeyFound> {
    KeySource::ALL
        .iter()
        .filter_map(|&source| source.places_with(home, xdg, app_data).into_iter().find(|path| path.is_file()).map(|path| KeyFound { source, path }))
        .collect()
}

/// The same for this person's home.
pub fn keys_found() -> Vec<KeyFound> {
    match crate::procinfo::home() {
        Some(home) => keys_found_with(&home, super::xdg_config().as_deref(), &AppData::here(&home)),
        None => Vec::new(),
    }
}

/// The keys of the file at `path`, as the reader of `source` finds them. A file that cannot be read says why; a file with no keys is an empty `KeyRead`.
pub fn read_keys(source: KeySource, path: &Path) -> Result<KeyRead, String> {
    Ok(match source {
        KeySource::Tmux => tmux::keys(&read_text(path)?),
        KeySource::Zellij => zellij::keys(&read_text(path)?),
        KeySource::Kitty => kitty::keys(&read_text(path)?),
        KeySource::Herdr => herdr::keys(&read_text(path)?),
        KeySource::WezTerm => wezterm::keys(&read_text(path)?),
        KeySource::Alacritty => alacritty::keys(&read_text(path)?),
        KeySource::Ghostty => ghostty::keys(&read_text(path)?),
        KeySource::Iterm => plist::keys_iterm(&plist::read_xml(path)?)?,
    })
}
