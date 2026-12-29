//! Bringing along what a person already set up in another terminal: its font and size, its colours, how much it keeps above
//! the screen, whether Option is Meta. Ghostty, WezTerm, iTerm2, Alacritty, Terminal.app and Windows Terminal each have a reader (a pure
//! function of the file's text, in `import/`) that puts what it understands into one neutral `Imported`, and says, with a
//! reason, what it left. Nothing is executed (a WezTerm file is Lua, and is read as text), nothing is read from a place the
//! person did not agree to (what is on this Mac is found by whether its file exists), and nothing is written without a
//! copy of the config as it was (`apply`; `undo` puts that back).
//!
//! The colours of a terminal become a look of Cursio's own: a file `schemes/imported-NAME.toml` beside the config, which
//! the window's list of looks reads (`theme::custom`). This file has no window code, so that the session server of another
//! computer and `cursio import` run it too.

mod alacritty;
mod ghostty;
mod plist;
mod wezterm;
mod windows_terminal;
mod herdr;
mod key_files;
mod keys;
mod kitty;
mod tmux;
mod zellij;
pub mod keys_cli;
pub mod keys_agent;
// A theme file that the window's Appearance page takes by hand (b3521): only the window asks for it, so the headless program does not have it.
pub mod theme_file;
// A theme of VS Code, read for its colours as data (Settings, Appearance, `Import theme`): it is shown to a person to look at before it is kept.
pub mod vscode;

pub use key_files::KeySource;
// Only the window's own parts ask which files of keys there are and read them: the headless program has no window to show them in.
#[allow(unused_imports)]
pub use key_files::{KeyFound, keys_found, read_keys};
// The three types of one file's plan are named through `import::` by the window's part that shows them and by the tests of the readers;
// the readers and the headless program reach them as `keys::`, so in the headless program the re-export is unused (its clippy said so).
#[allow(unused_imports)]
pub use keys::{KeyPlan, KeyRead, PrefixPlan};

use crate::config::{CellWidth, CursorBlink, CursorShapeSetting, OptionKey, Thicken};
use crate::config_edit::{self, Change, Pick};
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// A colour, as red, green and blue.
pub type Rgb = [u8; 3];

/// The most a settings file may be before it is not read: a terminal's settings are a few kilobytes, and an iTerm2 file
/// a few hundred.
const MOST_BYTES: u64 = 16 * 1024 * 1024;
/// The most lines of a text file that are read.
const MOST_LINES: usize = 20_000;
/// The longest line that is read.
const MOST_LINE: usize = 4096;
/// The most Cursio keeps above the screen (`Config::parse` clamps to it).
const MOST_SCROLLBACK: usize = 100_000;

// ---- where they are -----------------------------------------------------------------------------------------------

/// The terminals that can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Ghostty,
    WezTerm,
    Iterm,
    Alacritty,
    Terminal,
    /// Microsoft's terminal for Windows: one `settings.json` (JSON with comments) in the folder of its package.
    WindowsTerminal,
}

impl Source {
    pub const ALL: [Source; 6] = [Source::Ghostty, Source::WezTerm, Source::Iterm, Source::Alacritty, Source::Terminal, Source::WindowsTerminal];

    /// What `--from` says.
    pub fn word(self) -> &'static str {
        match self {
            Source::Ghostty => "ghostty",
            Source::WezTerm => "wezterm",
            Source::Iterm => "iterm",
            Source::Alacritty => "alacritty",
            Source::Terminal => "terminal",
            // What Windows Terminal is called by the program that starts it (`wt`): a short word, as the name of a look that is made of its colours has room for.
            Source::WindowsTerminal => "wt",
        }
    }

    /// What the dialog and the command line call it.
    pub fn title(self) -> &'static str {
        match self {
            Source::Ghostty => "Ghostty",
            Source::WezTerm => "WezTerm",
            Source::Iterm => "iTerm2",
            Source::Alacritty => "Alacritty",
            Source::Terminal => "Terminal.app",
            Source::WindowsTerminal => "Windows Terminal",
        }
    }

    pub fn from_word(word: &str) -> Option<Source> {
        match word.trim().to_ascii_lowercase().as_str() {
            "ghostty" => Some(Source::Ghostty),
            "wezterm" => Some(Source::WezTerm),
            "iterm" | "iterm2" => Some(Source::Iterm),
            "alacritty" => Some(Source::Alacritty),
            "terminal" | "terminal.app" => Some(Source::Terminal),
            "wt" | "windowsterminal" | "windows-terminal" | "windows terminal" => Some(Source::WindowsTerminal),
            _ => None,
        }
    }

    /// Where its settings are kept, in the order they are looked for, with the app data of a Windows account below `home` where the system puts it (what a test says, with a home of its own).
    #[cfg(test)]
    pub fn places(self, home: &Path, xdg: Option<&Path>) -> Vec<PathBuf> {
        self.places_with(home, xdg, &AppData::below(home))
    }

    /// Where its settings are kept, in the order they are looked for, with the folders of the app data of a Windows account given (`AppData::here`).
    pub fn places_with(self, home: &Path, xdg: Option<&Path>, app_data: &AppData) -> Vec<PathBuf> {
        let config = xdg.map_or_else(|| home.join(".config"), Path::to_path_buf);
        let support = home.join("Library").join("Application Support");
        let roaming = app_data.roaming.clone();
        match self {
            Source::Ghostty => vec![
                config.join("ghostty").join("config"),
                config.join("ghostty").join("config.ghostty"),
                support.join("com.mitchellh.ghostty").join("config"),
                support.join("com.mitchellh.ghostty").join("config.ghostty"),
            ],
            Source::WezTerm => vec![home.join(".wezterm.lua"), config.join("wezterm").join("wezterm.lua")],
            Source::Iterm => vec![home.join("Library").join("Preferences").join("com.googlecode.iterm2.plist")],
            // On Windows Alacritty reads `%APPDATA%\alacritty\alacritty.toml` and no other file (`%APPDATA%` is `AppData\Roaming`, below the home as the
            // system puts it), so there it is the first place; where there is no such folder (a Mac, a Linux) it is not a file and the rest are as they were.
            Source::Alacritty => vec![
                roaming.join("alacritty").join("alacritty.toml"),
                config.join("alacritty").join("alacritty.toml"),
                home.join(".alacritty.toml"),
                roaming.join("alacritty").join("alacritty.yml"),
                config.join("alacritty").join("alacritty.yml"),
                home.join(".alacritty.yml"),
            ],
            Source::Terminal => vec![home.join("Library").join("Preferences").join("com.apple.Terminal.plist")],
            // The folder of each package that Microsoft publishes (the Store's, the preview's, the canary's: `Packages\Microsoft.<name>_<publisher>`, where the
            // publisher is the same for all of them) holds `LocalState\settings.json`; a copy that is not a package (a zip, a package manager's) keeps its file in
            // `Microsoft\Windows Terminal`. They are below the home as the system puts them (`%LOCALAPPDATA%` is `AppData\Local`), and are looked for in that order.
            Source::WindowsTerminal => {
                let local = app_data.local.clone();
                let package = |name: &str| local.join("Packages").join(format!("Microsoft.{name}_8wekyb3d8bbwe")).join("LocalState").join("settings.json");
                vec![
                    package("WindowsTerminal"),
                    package("WindowsTerminalPreview"),
                    package("WindowsTerminalCanary"),
                    local.join("Microsoft").join("Windows Terminal").join("settings.json"),
                ]
            }
        }
    }
}

/// The folders of the app data of a Windows account: `%APPDATA%` (roaming) and `%LOCALAPPDATA%`. They are `AppData\Roaming` and `AppData\Local` below the home as the system puts them, and a person
/// or a company may have moved them (a redirected folder, a roaming profile on a server), so the settings of a terminal are looked for where the environment says and not only below the home.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppData {
    pub roaming: PathBuf,
    pub local: PathBuf,
}

impl AppData {
    /// Below `home`, where the system puts them.
    pub fn below(home: &Path) -> AppData {
        AppData { roaming: home.join("AppData").join("Roaming"), local: home.join("AppData").join("Local") }
    }

    /// What the environment names (`named`: `APPDATA` and `LOCALAPPDATA`, each where it is set and not empty), and below `home` for what it does not.
    pub fn named(home: &Path, roaming: Option<std::ffi::OsString>, local: Option<std::ffi::OsString>) -> AppData {
        let below = AppData::below(home);
        let take = |named: Option<std::ffi::OsString>, standard: PathBuf| named.filter(|folder| !folder.is_empty()).map_or(standard, PathBuf::from);
        AppData { roaming: take(roaming, below.roaming), local: take(local, below.local) }
    }

    /// For the account that runs this program: on Windows what its environment names, elsewhere below `home` (a Mac and a Linux have no such variables, and the places are not files there).
    pub fn here(home: &Path) -> AppData {
        if cfg!(windows) { AppData::named(home, std::env::var_os("APPDATA"), std::env::var_os("LOCALAPPDATA")) } else { AppData::below(home) }
    }
}

/// A terminal that left settings on this computer, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub source: Source,
    pub path: PathBuf,
}

/// Which terminals left settings under `home`, by whether their files are there: nothing is opened or read. The app data of a Windows account is below `home`, as a test with a home of its own has it.
#[cfg(test)]
pub fn found_in(home: &Path, xdg: Option<&Path>) -> Vec<Found> {
    found_with(home, xdg, &AppData::below(home))
}

/// `found_in` with the folders of the app data of a Windows account given (`AppData::here`).
pub fn found_with(home: &Path, xdg: Option<&Path>, app_data: &AppData) -> Vec<Found> {
    Source::ALL
        .iter()
        .filter_map(|&source| {
            source.places_with(home, xdg, app_data).into_iter().find(|path| path.is_file()).map(|path| Found { source, path })
        })
        .collect()
}

/// The same for this person's home.
pub fn found() -> Vec<Found> {
    match crate::procinfo::home() {
        Some(home) => found_with(&home, xdg_config().as_deref(), &AppData::here(&home)),
        None => Vec::new(),
    }
}

fn xdg_config() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|path| path.is_absolute())
}

// ---- what comes ---------------------------------------------------------------------------------------------------

/// The colours of a terminal, complete: what the file did not say is filled in (`Imported::notes` says how many).
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub fg: Rgb,
    pub bg: Rgb,
    pub cursor: Option<Rgb>,
    pub selection_bg: Option<Rgb>,
    /// What a selection's text is drawn in: Cursio keeps the text's own colours, so this one is not used.
    pub selection_fg: Option<Rgb>,
    pub ansi: [Rgb; 16],
}

/// Something of the other terminal's settings that did not come along, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub what: String,
    pub why: String,
}

/// What was read from one terminal, as Cursio would have it. A field that is `None` was not said.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    pub source: Source,
    pub font_family: Option<String>,
    pub font_size: Option<f32>,
    pub colours: Option<Palette>,
    /// What the other terminal calls the colours: a theme, a profile, a scheme.
    pub palette_name: Option<String>,
    pub scrollback: Option<usize>,
    pub option_as_meta: Option<bool>,
    pub copy_on_select: Option<bool>,
    pub cursor_style: Option<String>,
    pub shell: Option<String>,
    pub working_dir: Option<String>,
    pub opacity: Option<f32>,
    /// What was said of its key bindings, which are not brought along.
    pub keybinds_note: Vec<String>,
    pub skipped: Vec<Skipped>,
    /// Things worth knowing about what did come: a colour space ignored, a colour that was filled in.
    pub notes: Vec<String>,
    /// Things worth seeing before it is agreed to: the text cannot be read on its own background.
    pub warnings: Vec<String>,
    /// The shape of the cursor, where the other terminal's word for it is one that Cursio has the same of (`cursor_shape`); any other stays in
    /// `cursor_style` and is said as skipped.
    pub cursor_shape: Option<CursorShapeSetting>,
    /// Whether the cursor blinks, where the other terminal's word for it says what one of Cursio's three words says (`cursor_blink`).
    pub cursor_blink: Option<CursorBlink>,
    /// How much wider or narrower than the font's own a cell is drawn, where the other terminal says it (`font.cell_width`).
    pub cell_width: Option<CellWidth>,
    /// Whether the text is drawn with a second, fainter stroke, where the other terminal says it (`font.thicken`).
    pub thicken: Option<Thicken>,
    /// Which Option key is Alt, where the other terminal says it by side (`terminal.option_as_meta` in a word). Whoever sets it sets
    /// `option_as_meta` too (`set_option_key`), so a reader that knows only the yes or no is not left without.
    pub option_key: Option<OptionKey>,
    /// How long the cursor is lit and then dark, in milliseconds, where the other terminal says it and it is a time that Cursio's cursor can have
    /// (`terminal.cursor_blink_interval`, 100 to 2000; the speed is then `custom`).
    pub cursor_blink_interval: Option<u32>,
    /// Whether colours 16 to 255 are made from the look, where the other terminal says it (Ghostty's `palette-generate`: `terminal.extended_palette`).
    /// Not said is not set: Ghostty's own default is on, and an import never writes a setting that the file did not.
    pub extended_palette: Option<bool>,
    /// The room at the two sides of the text of a pane, in points, where the other terminal says it and it is one number for both (Ghostty's `window-padding-x`:
    /// `terminal.padding_x`, Settings, Terminal, Display, Horizontal padding), held to what Cursio takes (`config::PADDING_RANGE`).
    pub padding_x: Option<f32>,
    /// The room under the last row of the text of a pane, in points, where the other terminal says it (Ghostty's `window-padding-y`: `terminal.padding_y`, Vertical padding).
    pub padding_y: Option<f32>,
}

impl Imported {
    pub fn new(source: Source) -> Imported {
        Imported {
            source,
            font_family: None,
            font_size: None,
            colours: None,
            palette_name: None,
            scrollback: None,
            option_as_meta: None,
            copy_on_select: None,
            cursor_style: None,
            shell: None,
            working_dir: None,
            opacity: None,
            keybinds_note: Vec::new(),
            skipped: Vec::new(),
            notes: Vec::new(),
            warnings: Vec::new(),
            cursor_shape: None,
            cursor_blink: None,
            cell_width: None,
            thicken: None,
            option_key: None,
            cursor_blink_interval: None,
            extended_palette: None,
            padding_x: None,
            padding_y: None,
        }
    }

    pub(crate) fn skip(&mut self, what: impl Into<String>, why: impl Into<String>) {
        self.skipped.push(Skipped { what: what.into(), why: why.into() });
    }

    /// A cursor that blinks, or does not, as another terminal says it (`said` is that terminal's own word for it, shown with the skipped line). One
    /// that does not blink is Cursio's `auto`: it blinks only where a program asks it to. One that does blink has no twin, because Cursio has no blink
    /// that starts on and that a program may turn off, so it is skipped with the way to the three words that Cursio has (b330).
    pub(crate) fn set_blinks(&mut self, blinks: bool, said: &str) {
        if blinks {
            self.skip(
                format!("cursor blink ({said})"),
                "Cursio has no blink that starts on and that a program may turn off: Settings, Terminal, Cursor, Blink has Off, On and Auto",
            );
        } else {
            self.cursor_blink = Some(CursorBlink::Auto);
        }
    }

    /// How fast the cursor blinks, in the other terminal's own word for it (`WezTerm: blink rate`, `Alacritty: blink interval`) and number, in
    /// milliseconds between one change and the next, which is what Cursio's `cursor_blink_interval` is too. A number that a cursor of Cursio's can
    /// have (100 to 2000) is brought in; any other is said as skipped and not dropped without a word (b330).
    pub(crate) fn set_blink_interval(&mut self, word: &str, ms: f64) {
        let (least, most) = (f64::from(crate::config::BLINK_INTERVALS.0), f64::from(crate::config::BLINK_INTERVALS.1));
        if ms.is_finite() && (least..=most).contains(&ms) {
            self.cursor_blink_interval = Some(ms.round() as u32);
        } else {
            self.skip_blink_timing(word, &format!("{} ms", if ms.is_finite() { ms as i64 } else { 0 }));
        }
    }

    /// A blink time that Cursio's cursor cannot have, said as skipped with the times it can.
    pub(crate) fn skip_blink_timing(&mut self, word: &str, said: &str) {
        self.skip(
            format!("cursor {word} ({said})"),
            "Cursio's cursor can be lit and dark for 100 to 2000 ms: Settings, Terminal, Cursor, Blink interval",
        );
    }

    /// A name for the font that is safe to put in a file: no control characters, not empty, not long.
    pub(crate) fn set_font(&mut self, family: &str, size: Option<f32>) {
        let family: String = family.chars().filter(|ch| !ch.is_control()).collect();
        let family = crate::graphemes::head(family.trim(), 100);
        if !family.is_empty() {
            self.font_family = Some(family.to_string());
        }
        if let Some(size) = size.filter(|size| size.is_finite() && *size > 0.0) {
            let clamped = size.clamp(6.0, 72.0);
            if (clamped - size).abs() > f32::EPSILON {
                self.notes.push(format!("the text size {size} is outside what Cursio takes (6 to 72); {clamped} is used"));
            }
            self.font_size = Some(clamped);
        }
    }

    /// The Option key the other terminal says, by side: the word, and the yes or no behind it (`false` only for `special`).
    pub(crate) fn set_option_key(&mut self, key: OptionKey) {
        self.option_as_meta = Some(key.is_alt_somewhere());
        self.option_key = Some(key);
    }

    pub(crate) fn set_scrollback(&mut self, lines: usize) {
        if lines > MOST_SCROLLBACK {
            self.notes.push(format!("{lines} lines of scrollback is more than Cursio keeps; {MOST_SCROLLBACK} is used"));
        }
        self.scrollback = Some(lines.min(MOST_SCROLLBACK));
    }

    /// The width of a cell as another terminal says it (`said` is its own word for it, shown in a note). A share is kept as it is, held to what Cursio
    /// draws (80 to 130 per cent); a width of 100 per cent changes nothing and so brings nothing. Points are kept, held to a dozen of them.
    pub(crate) fn set_cell_width(&mut self, width: CellWidth, said: &str) {
        let kept = width.within();
        if kept != width {
            self.notes.push(format!("the cell width {said} is outside what Cursio draws (80 to 130 per cent of the font's width); {} is used", kept.word()));
        }
        if !kept.is_usual() {
            self.cell_width = Some(kept);
        }
    }

    /// Thicker text where another terminal draws it so. It comes as the one word of Settings, Terminal, Terminal font, Stroke weight that says it (`Thicker`, his A1163d: the row has no
    /// second strength to say), and `thicken` keeps the older word that the report and the JSON of `cursio import` have always said.
    pub(crate) fn set_thicken(&mut self, on: bool) {
        if on {
            self.thicken = Some(Thicken::Light);
        }
    }

    pub(crate) fn set_colours(&mut self, colours: Colours) {
        if !colours.any() {
            return;
        }
        let (palette, filled) = colours.finish();
        if filled > 0 {
            self.notes.push(format!(
                "{filled} of the colours were not in the file (text, background, or the 16 of ANSI); Cursio puts its own in their place"
            ));
        }
        self.colours = Some(palette);
    }

    /// What is left to do once the file is read: the settings that Cursio has no place for are said to be skipped, with a
    /// reason, and the text's contrast is looked at.
    pub(crate) fn finish(mut self) -> Imported {
        if let Some(style) = self.cursor_style.clone() {
            self.skip(
                format!("cursor style ({style})"),
                "Cursio's cursor has the shape a program asks for, unless one is set: Settings, Terminal, Cursor, Shape",
            );
        }
        if self.cursor_shape.is_some() {
            // The other terminals take the shape as the one a program may change (vim does); Cursio's fixed shape is the one that stays.
            self.notes.push(
                "the cursor's shape stays as it is set, also where a program asks for another one (vim does): Settings, Terminal, Cursor, Shape: Auto lets a program change it"
                    .to_string(),
            );
        }
        if let Some(shell) = self.shell.clone() {
            self.skip(format!("shell ({shell})"), "Cursio starts your login shell, whatever it is");
        }
        if let Some(dir) = self.working_dir.clone() {
            self.skip(format!("starting folder ({dir})"), "Cursio opens a tab in the folder of the project");
        }
        if let Some(opacity) = self.opacity.filter(|opacity| *opacity < 0.999) {
            self.skip(
                format!("window opacity ({opacity:.2})"),
                "Cursio blurs the desktop behind the window instead: Settings, Appearance, Translucent window",
            );
        }
        if let Some(palette) = self.colours.clone() {
            if palette.selection_fg.is_some() {
                self.skip("selection text colour", "Cursio keeps the colours of the text that is selected");
            }
            let ratio = contrast(palette.fg, palette.bg);
            if ratio < 4.5 {
                self.warnings.push(format!(
                    "the text colour {} on the background {} has a contrast of {ratio:.1} to 1, under the 4.5 that is comfortable to read",
                    hex(palette.fg),
                    hex(palette.bg)
                ));
            }
        }
        self
    }

    /// Whether anything came at all.
    pub fn is_empty(&self) -> bool {
        self.font_family.is_none()
            && self.font_size.is_none()
            && self.colours.is_none()
            && self.scrollback.is_none()
            && self.option_as_meta.is_none()
            && self.copy_on_select.is_none()
            && self.cursor_shape.is_none()
            && self.cursor_blink.is_none()
            && self.cell_width.is_none()
            && self.thicken.is_none()
            && self.cursor_blink_interval.is_none()
            && self.extended_palette.is_none()
            && self.padding_x.is_none()
            && self.padding_y.is_none()
    }

    /// The name the colours are given in Cursio's list of looks.
    pub fn scheme_name(&self) -> String {
        match &self.palette_name {
            Some(name) => format!("Imported: {} {}", self.source.title(), name),
            None => format!("Imported: {} colours", self.source.title()),
        }
    }

    /// What would come, as lines of a label and a value, for the dialog and the command line.
    pub fn comes(&self) -> Vec<(&'static str, String)> {
        let mut lines = Vec::new();
        match (&self.font_family, self.font_size) {
            (Some(family), Some(size)) => lines.push(("Font", format!("{family}, {size} pt"))),
            (Some(family), None) => lines.push(("Font", family.clone())),
            (None, Some(size)) => lines.push(("Text size", format!("{size} pt"))),
            (None, None) => {}
        }
        if let Some(palette) = &self.colours {
            lines.push((
                "Colours",
                format!("{} (text {} on {}, and the 16 of ANSI)", self.scheme_name(), hex(palette.fg), hex(palette.bg)),
            ));
        }
        if let Some(lines_kept) = self.scrollback {
            lines.push(("Scrollback", format!("{} line{}", grouped(lines_kept), if lines_kept == 1 { "" } else { "s" })));
        }
        if let Some(key) = self.option_key {
            lines.push((
                "Option key",
                match key {
                    OptionKey::Alt => "sends Escape before the key (meta)".into(),
                    OptionKey::Special => "types special characters".into(),
                    OptionKey::Left => "the left Option key sends Escape before the key, the right one types special characters".into(),
                    OptionKey::Right => "the right Option key sends Escape before the key, the left one types special characters".into(),
                    OptionKey::Auto => "sends Escape before the key, except where the layout types a plain sign".into(),
                },
            ));
        } else if let Some(on) = self.option_as_meta {
            lines.push(("Option key", if on { "sends Escape before the key (meta)".into() } else { "types special characters".into() }));
        }
        if let Some(on) = self.copy_on_select {
            lines.push(("Copy on select", if on { "on".into() } else { "off".into() }));
        }
        if let Some(shape) = self.cursor_shape {
            lines.push(("Cursor shape", shape.word().to_string()));
        }
        if let Some(blink) = self.cursor_blink {
            lines.push((
                "Cursor blink",
                match blink {
                    CursorBlink::Off => "never".into(),
                    CursorBlink::On => "always".into(),
                    CursorBlink::Auto => "when a program asks for it".into(),
                },
            ));
        }
        if let Some(ms) = self.cursor_blink_interval {
            lines.push(("Cursor blink interval", format!("{ms} ms")));
        }
        if let Some(width) = self.cell_width {
            lines.push(("Cell width", width.word()));
        }
        if self.thicken.is_some() {
            lines.push(("Stroke weight", crate::config::StrokeWeight::Thicker.word().to_string()));
        }
        if let Some(on) = self.extended_palette {
            lines.push((
                "Extended palette",
                if on { "colours 16 to 255 made from the look".into() } else { "colours 16 to 255 as xterm has them".into() },
            ));
        }
        if let Some(room) = self.padding_x {
            lines.push(("Horizontal padding", format!("{room} pt")));
        }
        if let Some(room) = self.padding_y {
            lines.push(("Vertical padding", format!("{room} pt")));
        }
        lines
    }
}

/// 10000 as 10,000.
pub fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

// ---- colours ------------------------------------------------------------------------------------------------------

/// The colours of a terminal as they are read, each of which may be missing.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Colours {
    pub fg: Option<Rgb>,
    pub bg: Option<Rgb>,
    pub cursor: Option<Rgb>,
    pub selection_bg: Option<Rgb>,
    pub selection_fg: Option<Rgb>,
    pub ansi: [Option<Rgb>; 16],
}

/// The sixteen of the Tango palette, which stand in for any that a file does not say.
const TANGO: [Rgb; 16] = [
    [0x2e, 0x34, 0x36],
    [0xcc, 0x00, 0x00],
    [0x4e, 0x9a, 0x06],
    [0xc4, 0xa0, 0x00],
    [0x34, 0x65, 0xa4],
    [0x75, 0x50, 0x7b],
    [0x06, 0x98, 0x9a],
    [0xd3, 0xd7, 0xcf],
    [0x55, 0x57, 0x53],
    [0xef, 0x29, 0x29],
    [0x8a, 0xe2, 0x34],
    [0xfc, 0xe9, 0x4f],
    [0x72, 0x9f, 0xcf],
    [0xad, 0x7f, 0xa8],
    [0x34, 0xe2, 0xe2],
    [0xee, 0xee, 0xec],
];

impl Colours {
    pub(crate) fn any(&self) -> bool {
        self.fg.is_some()
            || self.bg.is_some()
            || self.cursor.is_some()
            || self.selection_bg.is_some()
            || self.selection_fg.is_some()
            || self.ansi.iter().any(Option::is_some)
    }

    /// What this lacks, taken from `base`.
    pub(crate) fn under(&mut self, base: &Colours) {
        self.fg = self.fg.or(base.fg);
        self.bg = self.bg.or(base.bg);
        self.cursor = self.cursor.or(base.cursor);
        self.selection_bg = self.selection_bg.or(base.selection_bg);
        self.selection_fg = self.selection_fg.or(base.selection_fg);
        for (mine, theirs) in self.ansi.iter_mut().zip(base.ansi) {
            *mine = mine.or(theirs);
        }
    }

    /// The whole palette, and how many of the text, the background and the sixteen were not said.
    pub(crate) fn finish(self) -> (Palette, usize) {
        let light = self.bg.is_some_and(|bg| luminance(bg) > 0.35) || (self.bg.is_none() && self.fg.is_some_and(|fg| luminance(fg) < 0.35));
        let mut filled = 0;
        let mut take = |value: Option<Rgb>, stand_in: Rgb| match value {
            Some(value) => value,
            None => {
                filled += 1;
                stand_in
            }
        };
        let bg = take(self.bg, if light { [0xff, 0xff, 0xff] } else { [0x1e, 0x1e, 0x1e] });
        let fg = take(self.fg, if light { [0x2e, 0x34, 0x36] } else { [0xd3, 0xd7, 0xcf] });
        let mut ansi = [[0u8; 3]; 16];
        for (at, slot) in ansi.iter_mut().enumerate() {
            *slot = take(self.ansi[at], TANGO[at]);
        }
        (Palette { fg, bg, cursor: self.cursor, selection_bg: self.selection_bg, selection_fg: self.selection_fg, ansi }, filled)
    }
}

/// A colour as a file writes it: `#rrggbb`, `rrggbb`, `0xrrggbb`, `#rgb`, or the `rgb:rr/gg/bb` of X.
pub(crate) fn colour(text: &str) -> Option<Rgb> {
    let text = text.trim().trim_matches(|ch| ch == '"' || ch == '\'');
    if let Some(parts) = text.strip_prefix("rgb:") {
        let mut channels = parts.split('/');
        let mut out = [0u8; 3];
        for slot in &mut out {
            let part = channels.next()?;
            if part.is_empty() || part.len() > 4 || !part.chars().all(|ch| ch.is_ascii_hexdigit()) {
                return None;
            }
            // `f`, `ff`, `fff` and `ffff` are all the same fraction of full.
            let value = u32::from_str_radix(part, 16).ok()?;
            let most = (1u32 << (4 * part.len())) - 1;
            *slot = ((value * 255 + most / 2) / most) as u8;
        }
        return channels.next().is_none().then_some(out);
    }
    let digits = text.strip_prefix('#').or_else(|| text.strip_prefix("0x")).or_else(|| text.strip_prefix("0X")).unwrap_or(text);
    if !digits.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    match digits.len() {
        6 => {
            let value = u32::from_str_radix(digits, 16).ok()?;
            Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
        }
        3 => {
            let mut out = [0u8; 3];
            for (slot, ch) in out.iter_mut().zip(digits.chars()) {
                let value = ch.to_digit(16)? as u8;
                *slot = value * 17;
            }
            Some(out)
        }
        _ => None,
    }
}

/// A colour as `#rrggbb`.
pub fn hex(colour: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", colour[0], colour[1], colour[2])
}

/// Red, green and blue as fractions of full, from 0 to 1, to the number a file holds.
pub(crate) fn from_fractions(red: f64, green: f64, blue: f64) -> Rgb {
    let part = |value: f64| (if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 } * 255.0).round() as u8;
    [part(red), part(green), part(blue)]
}

/// How bright a colour is to the eye, from 0 to 1.
pub fn luminance(colour: Rgb) -> f64 {
    let line = |part: u8| {
        let part = f64::from(part) / 255.0;
        if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * line(colour[0]) + 0.7152 * line(colour[1]) + 0.0722 * line(colour[2])
}

/// How far apart two colours are to the eye, as the web counts it: 1 for one colour, 21 for black on white.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `toward` of the way from `from` to `to`.
fn mix(from: Rgb, to: Rgb, toward: f64) -> Rgb {
    let part = |from: u8, to: u8| (f64::from(from) + (f64::from(to) - f64::from(from)) * toward).round() as u8;
    [part(from[0], to[0]), part(from[1], to[1]), part(from[2], to[2])]
}

// ---- the look that is made of the colours -----------------------------------------------------------------------------

/// What a look of Cursio's own, made of another terminal's colours, is in a file: `schemes/NAME.toml` beside the config.
#[derive(Clone, Debug, PartialEq)]
pub struct SchemeFile {
    /// The file's name without its extension: what `theme = "..."` says.
    pub id: String,
    pub name: String,
    pub light: bool,
    pub bg: Rgb,
    pub fg: Rgb,
    pub cursor: Rgb,
    /// The letter under the block of the cursor: none is the background, as it is in a file that says nothing of it.
    pub cursor_text: Option<Rgb>,
    pub selection: Rgb,
    /// The colour of the letters in a selection: none is that they keep their own, as they do in a file that says nothing of it.
    pub selection_text: Option<Rgb>,
    pub accent: Rgb,
    pub ansi: [Rgb; 16],
}

#[derive(Deserialize)]
struct SchemeToml {
    name: String,
    family: String,
    background: String,
    foreground: String,
    cursor: Option<String>,
    cursor_text: Option<String>,
    selection: Option<String>,
    selection_text: Option<String>,
    accent: Option<String>,
    ansi: Vec<String>,
}

/// The ids of the looks that came from another terminal begin with this.
pub const ID_PREFIX: &str = "imported-";

impl SchemeFile {
    pub fn from_palette(id: String, name: String, palette: &Palette) -> SchemeFile {
        let light = luminance(palette.bg) > 0.35;
        // The blue of ANSI that stands out most from the background is what the window's own accents are made of.
        let accent = [palette.ansi[4], palette.ansi[12], palette.ansi[6], palette.ansi[14]]
            .into_iter()
            .max_by(|a, b| contrast(*a, palette.bg).total_cmp(&contrast(*b, palette.bg)))
            .unwrap_or(palette.ansi[4]);
        SchemeFile {
            id,
            name,
            light,
            bg: palette.bg,
            fg: palette.fg,
            cursor: palette.cursor.unwrap_or(palette.fg),
            cursor_text: None,
            selection: palette.selection_bg.unwrap_or_else(|| mix(palette.bg, palette.fg, 0.28)),
            selection_text: None,
            accent,
            ansi: palette.ansi,
        }
    }

    /// The file's words.
    pub fn render(&self) -> String {
        let ansi: Vec<String> = self.ansi.iter().map(|colour| format!("\"{}\"", hex(*colour))).collect();
        // The name goes in a string of TOML between quotes: a quote or a backslash would end or escape it, and a control character (the line break that
        // Lua says by `\n` in a name) is no TOML at all, so the look would be a file that the list of looks cannot read.
        let name: String = self.name.chars().filter(|ch| !ch.is_control() && !matches!(ch, '"' | '\\')).collect();
        // A line for a colour that a look says and is no part of the file otherwise: a look that says none is the file that it always was.
        let letters: String = [("cursor_text", self.cursor_text), ("selection_text", self.selection_text)]
            .into_iter()
            .filter_map(|(key, said)| said.map(|colour| format!("{key} = \"{}\"\n", hex(colour))))
            .collect();
        format!(
            "# A look of Cursio's, made by `cursio import` from the colours of another terminal. `theme = \"{}\"` in config.toml\n\
             # chooses it; the file can be edited or deleted.\n\
             name = \"{}\"\nfamily = \"{}\"\nbackground = \"{}\"\nforeground = \"{}\"\ncursor = \"{}\"\nselection = \"{}\"\naccent = \"{}\"\n\
             {}ansi = [{}]\n",
            self.id,
            name,
            if self.light { "light" } else { "dark" },
            hex(self.bg),
            hex(self.fg),
            hex(self.cursor),
            hex(self.selection),
            hex(self.accent),
            letters,
            ansi.join(", ")
        )
    }

    /// A file read back: it is what a person may have edited, so every colour is looked at.
    pub fn parse(id: &str, text: &str) -> Result<SchemeFile, String> {
        if text.len() > 16 * 1024 {
            return Err("is longer than a look can be".into());
        }
        let file: SchemeToml = toml::from_str(text).map_err(|error| error.message().to_string())?;
        let one = |what: &str, text: &str| colour(text).ok_or_else(|| format!("{what} {text:?} is not a colour"));
        if file.ansi.len() != 16 {
            return Err(format!("has {} ansi colours, and wants 16", file.ansi.len()));
        }
        let mut ansi = [[0u8; 3]; 16];
        for (slot, text) in ansi.iter_mut().zip(&file.ansi) {
            *slot = one("an ansi colour", text)?;
        }
        // The control characters and the marks that turn a line round (`wire::is_turning`: a file may come from anywhere, and the name is drawn in the picker) go first and the sixty are letters of
        // the name; the cut is between whole clusters, so a flag or a family on the edge is kept whole or left out, never half (b163).
        let name: String = file.name.chars().filter(|ch| !ch.is_control() && !crate::wire::is_turning(*ch)).collect();
        let name = crate::graphemes::head(&name, 60).to_string();
        if name.trim().is_empty() {
            return Err("has no name".into());
        }
        let (bg, fg) = (one("the background", &file.background)?, one("the foreground", &file.foreground)?);
        let light = match file.family.trim().to_ascii_lowercase().as_str() {
            "light" => true,
            "dark" => false,
            other => return Err(format!("says family {other:?}, which is light or dark")),
        };
        Ok(SchemeFile {
            id: id.to_string(),
            name,
            light,
            bg,
            fg,
            cursor: file.cursor.as_deref().map(|text| one("the cursor", text)).transpose()?.unwrap_or(fg),
            cursor_text: file.cursor_text.as_deref().map(|text| one("the letter under the cursor", text)).transpose()?,
            selection: file.selection.as_deref().map(|text| one("the selection", text)).transpose()?.unwrap_or_else(|| mix(bg, fg, 0.28)),
            selection_text: file.selection_text.as_deref().map(|text| one("the letters of the selection", text)).transpose()?,
            accent: file.accent.as_deref().map(|text| one("the accent", text)).transpose()?.unwrap_or(ansi[4]),
            ansi,
        })
    }
}

/// The folder the looks that came from other terminals are in: beside the config file.
pub fn schemes_dir() -> PathBuf {
    // A test that has its own list of looks has its own folder of them too: what the window deletes or reads is that folder.
    #[cfg(all(test, feature = "gui"))]
    if let Some(dir) = OWN_SCHEMES_DIR.with(|own| own.borrow().clone()) {
        return dir;
    }
    schemes_dir_of(&crate::config::config_path())
}

#[cfg(all(test, feature = "gui"))]
thread_local! {
    /// The folder that a test's own list of looks was last read from, on the test's own thread: what the window means by "the folder of looks"
    /// while the test has its own list, so that a look the window deletes is a file of the test's own folder and no other.
    static OWN_SCHEMES_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// A test that has its own list of looks says here the folder it read the list from (`theme::custom::OwnList` does), so that `schemes_dir` names that one.
#[cfg(all(test, feature = "gui"))]
pub(crate) fn use_schemes_dir_of_test(dir: &Path) {
    OWN_SCHEMES_DIR.with(|own| *own.borrow_mut() = Some(dir.to_path_buf()));
}

fn schemes_dir_of(config_file: &Path) -> PathBuf {
    config_file.parent().map_or_else(|| PathBuf::from("schemes"), |dir| dir.join("schemes"))
}

/// Every look in the folder, read: a file that is not a look is left out and named in the second list. Only the window dresses
/// itself in looks, so the headless build leaves this out.
pub fn read_schemes(dir: &Path) -> (Vec<SchemeFile>, Vec<String>) {
    let (mut found, mut broken) = (Vec::new(), Vec::new());
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (found, broken);
    };
    let mut names: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let id = path.file_name()?.to_str()?.strip_suffix(".toml")?.to_string();
            (valid_id(&id)).then_some((id, path))
        })
        .collect();
    names.sort();
    // A folder with a thousand files is not a list of looks.
    names.truncate(64);
    for (id, path) in names {
        let read = read_limited(&path, 16 * 1024).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        match read.and_then(|text| SchemeFile::parse(&id, &text)) {
            Ok(file) => found.push(file),
            Err(problem) => broken.push(format!("{}: {problem}", path.display())),
        }
    }
    (found, broken)
}

/// Whether a word can be the id of a look that was brought along: `imported-` and then letters, digits and dashes.
pub fn valid_id(id: &str) -> bool {
    id.len() <= 64
        && id.len() > ID_PREFIX.len()
        && id.starts_with(ID_PREFIX)
        && id.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
}

/// The id of a look that came from another terminal, or of one that a person wrote by hand and the window has seen in the
/// folder (`register_hand_id`), as a word that lives for the whole run (what `ThemeChoice::Scheme` holds). There is room for 256
/// of each, so that a file with a thousand different words cannot grow the memory without end.
pub fn intern(id: &str) -> Option<&'static str> {
    static KNOWN: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    intern_in(&mut KNOWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner()), id, 256).or_else(|| known_by_hand(id))
}

/// How many ids of looks written by hand are kept.
const MOST_HAND_IDS: usize = 256;

/// The ids of the looks that a person wrote by hand (`schemes/NAME.toml`, build101 t3) that a reading of the folder has met: a
/// name that is in the folder is a word for `theme = "..."`, and a name that is not stays what it always was, no choice (the system's
/// look, with nothing said against it). A file that has a mistake is met as well, so that the word names it and the look comes
/// when the file is mended.
static HAND_IDS: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());

/// Whether a file's name can be the id of a look written by hand: lower-case letters, digits and dashes, not many, and not
/// the start of an id that came from another terminal (those files have their own reader).
pub fn hand_id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && !id.starts_with('-')
        && !id.starts_with(ID_PREFIX)
        && id.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
}

/// A look written by hand is met: its id lives for the whole run from now on, and `intern` knows it. None for a word that is no id.
pub fn register_hand_id(id: &str) -> Option<&'static str> {
    if !hand_id_ok(id) {
        return None;
    }
    let mut known = HAND_IDS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(found) = known.iter().find(|known| **known == id) {
        return Some(found);
    }
    if known.len() >= MOST_HAND_IDS {
        return None;
    }
    let leaked: &'static str = Box::leak(id.to_string().into_boxed_str());
    known.push(leaked);
    Some(leaked)
}

fn known_by_hand(id: &str) -> Option<&'static str> {
    HAND_IDS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).iter().find(|known| **known == id).copied()
}

fn intern_in(known: &mut Vec<&'static str>, id: &str, most: usize) -> Option<&'static str> {
    if !valid_id(id) {
        return None;
    }
    if let Some(found) = known.iter().find(|known| **known == id) {
        return Some(found);
    }
    if known.len() >= most {
        return None;
    }
    let leaked: &'static str = Box::leak(id.to_string().into_boxed_str());
    known.push(leaked);
    Some(leaked)
}

/// What a look is called in a file name: `imported-ghostty-nord`. Only ASCII letters and digits go into it, so a name with a letter
/// outside ASCII (Russian, Japanese, an emoji, an accent) loses that letter, and two such names of one terminal would be one id and
/// one file, the second look written over the first. The id of such a name ends with the first eight digits of the SHA-256 of the
/// name's bytes (`imported-terminal-colours-1eecfcaa`, at most 60 bytes, which `valid_id` takes); the id of a name that is ASCII is
/// what it always was.
pub fn scheme_id(source: Source, name: Option<&str>) -> String {
    let name = name.unwrap_or("colours");
    let mut slug = String::new();
    for ch in name.chars() {
        if ch.is_alphanumeric() && ch.is_ascii() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug: String = slug.trim_matches('-').chars().take(32).collect();
    let slug = slug.trim_end_matches('-');
    let slug = if slug.is_empty() { "colours" } else { slug };
    if name.is_ascii() {
        format!("{ID_PREFIX}{}-{slug}", source.word())
    } else {
        format!("{ID_PREFIX}{}-{slug}-{}", source.word(), &crate::sha256::hex(name.as_bytes())[..8])
    }
}

// ---- reading a file -----------------------------------------------------------------------------------------------

/// A regular file's bytes, if it is a file and not more than `most` of them.
pub(crate) fn read_limited(path: &Path, most: u64) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let metadata = std::fs::metadata(path).map_err(|error| crate::io_words::cannot("read", path.display(), &error))?;
    if !metadata.is_file() {
        return Err(format!("{} is not a file", path.display()));
    }
    if metadata.len() > most {
        return Err(format!("{} is {} bytes, which is more than the {most} that are read", path.display(), metadata.len()));
    }
    let file = std::fs::File::open(path).map_err(|error| crate::io_words::cannot("read", path.display(), &error))?;
    let mut bytes = Vec::new();
    file.take(most + 1).read_to_end(&mut bytes).map_err(|error| crate::io_words::cannot("read", path.display(), &error))?;
    if bytes.len() as u64 > most {
        return Err(format!("{} is longer than the {most} bytes that are read", path.display()));
    }
    Ok(bytes)
}

/// What is said of a file that is saved as UTF-16: a plain line that goes after `cannot read PATH:`, in the manner of `io_words`.
pub(crate) const UTF16_WORDS: &str = "the file is saved as UTF-16, Cursio reads UTF-8";
const UTF32_WORDS: &str = "the file is saved as UTF-32, Cursio reads UTF-8";

/// Why the bytes of a text file cannot be read as the UTF-8 that Cursio reads, when they are UTF-16 (a byte-order mark of either order, or the NUL byte
/// beside nearly every letter that English text has in UTF-16) or UTF-32 (its mark). Windows editors and PowerShell's `>` save so. Read as UTF-8 such a
/// file gave letters with NUL bytes between them, every key and colour of it was lost, and what came back was a look that read as "nothing found".
pub(crate) fn wide_words(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xFE, 0x00, 0x00]) || bytes.starts_with(&[0x00, 0x00, 0xFE, 0xFF]) {
        return Some(UTF32_WORDS);
    }
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return Some(UTF16_WORDS);
    }
    // A file with no mark: a quarter of its first page is NUL bytes (UTF-16 of English text is half). A stray NUL in a page of text is a damaged file.
    let page = &bytes[..bytes.len().min(4096)];
    let nuls = page.iter().filter(|byte| **byte == 0).count();
    (page.len() >= 4 && nuls * 4 >= page.len()).then_some(UTF16_WORDS)
}

/// The line for a file that is saved so (`cannot read ~/.config/ghostty/config: the file is saved as UTF-16, Cursio reads UTF-8`), and none for one that is not.
pub(crate) fn wide_line(path: &Path, bytes: &[u8]) -> Option<String> {
    wide_words(bytes).map(|words| format!("cannot read {}: {words}", path.display()))
}

fn read_text(path: &Path) -> Result<String, String> {
    let bytes = read_limited(path, MOST_BYTES)?;
    if let Some(line) = wide_line(path, &bytes) {
        return Err(line);
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok(text.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(text))
}

/// A file that a config names (a Ghostty theme, an Alacritty colour file) was turned away for how it is saved: `parse` is told only that nothing came
/// back and says the file is missing, so the line that `parse` made for it is given the true reason, and is added when there is none to change.
fn explain(imported: &mut Imported, unread: Vec<(String, String)>) {
    for (what, why) in unread {
        match imported.skipped.iter_mut().find(|skip| skip.what == what) {
            Some(skip) => skip.why = why,
            None => imported.skip(what, why),
        }
    }
}

/// What of `source` is in the file at `path`. `home` is where the files that it names (a Ghostty theme, an Alacritty
/// colour file) are looked for.
pub fn load(source: Source, path: &Path, home: &Path) -> Result<Imported, String> {
    let imported = match source {
        Source::Ghostty => {
            let text = read_text(path)?;
            let themes = ghostty::theme_places(home, xdg_config().as_deref(), path);
            let unread = std::cell::RefCell::new(Vec::new());
            let found = |name: &str| ghostty::find_theme_noting(&themes, name, &|why| unread.borrow_mut().push((format!("theme \"{name}\""), why)));
            let mut imported = ghostty::parse(&text, &found);
            explain(&mut imported, unread.into_inner());
            imported
        }
        Source::WezTerm => wezterm::parse(&read_text(path)?),
        Source::Alacritty => {
            let text = read_text(path)?;
            let unread = std::cell::RefCell::new(Vec::new());
            let read_import = |named: &str| alacritty::read_import_noting(home, named, &|why| unread.borrow_mut().push((format!("import {named}"), why)));
            let mut imported = if path.extension().is_some_and(|ext| ext == "yml" || ext == "yaml") {
                alacritty::parse_yaml(&text)
            } else {
                alacritty::parse_toml(&text, &read_import)
            };
            explain(&mut imported, unread.into_inner());
            imported
        }
        Source::Iterm => plist::parse_iterm(&plist::read_xml(path)?)?,
        Source::Terminal => plist::parse_terminal(&plist::read_xml(path)?, &plist::plutil_xml)?,
        Source::WindowsTerminal => windows_terminal::parse(&read_text(path)?),
    };
    Ok(imported.finish())
}

// ---- what is written ----------------------------------------------------------------------------------------------

/// What an import writes: the look, and the changes of the config.
#[derive(Debug, PartialEq)]
pub struct Plan {
    pub scheme: Option<SchemeFile>,
    pub changes: Vec<Change>,
}

/// What would be written for this, by the same `Pick`s that the Settings window writes with.
pub fn plan(imported: &Imported) -> Plan {
    let mut picks = Vec::new();
    if let Some(family) = &imported.font_family {
        picks.push(Pick::FontFamily(family.clone()));
    }
    if let Some(size) = imported.font_size {
        picks.push(Pick::FontSize(size));
    }
    if let Some(lines) = imported.scrollback {
        picks.push(Pick::Scrollback(lines));
    }
    if let Some(key) = imported.option_key {
        picks.push(Pick::OptionKey(key));
    } else if let Some(on) = imported.option_as_meta {
        picks.push(Pick::OptionAsMeta(on));
    }
    if let Some(on) = imported.copy_on_select {
        picks.push(Pick::CopyOnSelect(on));
    }
    if let Some(shape) = imported.cursor_shape {
        picks.push(Pick::CursorShape(shape));
    }
    if let Some(blink) = imported.cursor_blink {
        picks.push(Pick::CursorBlink(blink));
    }
    if let Some(ms) = imported.cursor_blink_interval {
        picks.push(Pick::CursorBlinkInterval(ms));
    }
    if let Some(width) = imported.cell_width {
        picks.push(Pick::FontCellWidth(width));
    }
    if imported.thicken.is_some() {
        picks.push(Pick::StrokeWeight(crate::config::StrokeWeight::Thicker));
    }
    if let Some(on) = imported.extended_palette {
        picks.push(Pick::ExtendedPalette(on));
    }
    if let Some(room) = imported.padding_x {
        picks.push(Pick::TerminalPaddingX(room));
    }
    if let Some(room) = imported.padding_y {
        picks.push(Pick::TerminalPaddingY(room));
    }
    let scheme = imported.colours.as_ref().map(|palette| {
        SchemeFile::from_palette(scheme_id(imported.source, imported.palette_name.as_deref()), imported.scheme_name(), palette)
    });
    if let Some(scheme) = &scheme {
        picks.push(Pick::Theme(crate::config::ThemeChoice::from_word(&scheme.id)));
    }
    Plan { scheme, changes: picks.iter().flat_map(Pick::changes).collect() }
}

/// What an import did.
#[derive(Debug, PartialEq)]
pub struct Applied {
    pub config: PathBuf,
    /// The config as it was, kept before anything was written (none when there was no config).
    pub backup: Option<PathBuf>,
    pub scheme_file: Option<PathBuf>,
    pub scheme_id: Option<String>,
}

/// The time as a file name has it: `20261013-142700`, in UTC.
pub fn stamp(unix_seconds: u64) -> String {
    let days = (unix_seconds / 86_400) as i64;
    let rest = unix_seconds % 86_400;
    // The days since 1970-01-01 as a date (Howard Hinnant's civil_from_days).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = if month_part < 10 { month_part + 3 } else { month_part - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}{month:02}{day:02}-{:02}{:02}{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

fn now_seconds() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Where what is needed to take an import back is kept.
fn undo_file(undo_dir: &Path) -> PathBuf {
    undo_dir.join("import-undo.json")
}

/// Where what an import keeps of a look that it writes over is, from before the look is written until the import is kept (`Writing::put_look`).
fn pending_file(undo_dir: &Path) -> PathBuf {
    undo_dir.join("import-pending.json")
}

/// Writes what `imported` comes to into the config at `config_file` (made when there is none) and the look beside it, after
/// copying the config as it was to `NAME.cursio-backup-TIME`. What it did is kept in `undo_in`'s record in `undo_dir`. An import is all
/// or nothing: one that fails leaves the disk as it found it, apart from what somebody else wrote there since (that is theirs, and
/// stays) and what could not be taken back (the error says which). One that is cut off (the process ends) leaves what it had written by then, and a look that it wrote over is put back by the next import or undo (`settle_cut_off`).
pub fn apply_in(config_file: &Path, undo_dir: &Path, imported: &Imported, unix_seconds: u64) -> Result<Applied, String> {
    apply_pausing(config_file, undo_dir, imported, unix_seconds, &mut || {})
}

/// How long an import waits for the turn of the config's folder, as every other writer of a file does (`install::hold`).
const TURN_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// `apply_in`, and `written` is what is done once the look is on the disk and before the config is changed: nothing in the program, and in a test the person who saves the config,
/// or the program that will not let it be written, in that moment.
fn apply_pausing(config_file: &Path, undo_dir: &Path, imported: &Imported, unix_seconds: u64, written: &mut dyn FnMut()) -> Result<Applied, String> {
    apply_waiting(config_file, undo_dir, imported, unix_seconds, written, TURN_WAIT)
}

/// `apply_pausing`, with the time that the turn of the config's folder is waited for.
fn apply_waiting(config_file: &Path, undo_dir: &Path, imported: &Imported, unix_seconds: u64, written: &mut dyn FnMut(), wait: std::time::Duration) -> Result<Applied, String> {
    let plan = plan(imported);
    if plan.changes.is_empty() {
        return Err("nothing came along from it, so nothing is written".into());
    }
    // The turn of the config's folder is kept from the first read to the last write, or to the last thing taken back: a save of Cursio's own waits for the whole import and
    // does not come between its steps. A turn that another program will not give up is no turn to go on without, with several files to write; the error is the person's to read,
    // and the log is told nothing (it would say that a change went on without its turn).
    let turn = crate::install::hold_for(config_file, wait, |_| {});
    if turn.gave_up() {
        return Err(format!(
            "another program has been changing the files beside {} for too long, so nothing was written; say it again",
            crate::install::shown(config_file)
        ));
    }
    // An import that was cut off before this one is put right first: what the person had is what this one is made over, and what it can be taken back to.
    settle_cut_off(undo_dir, Some(config_file))?;
    // A config that cannot be changed is found out before anything is written beside it.
    let before = match std::fs::read_to_string(config_file) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(crate::io_words::cannot("read", config_file.display(), &error)),
    };
    let template = crate::config::template();
    let was = before.as_deref().unwrap_or(&template);
    let planned = config_edit::apply(was, &plan.changes).map_err(|problem| format!("{} {problem}", config_file.display()))?;
    let mut writing = Writing::new(config_file);
    // The mark of UTF-8 in front of the text is not a line of the file (`save_unless_moved` writes nothing for a text that is the same but for it).
    writing.changes_config = planned.trim_start_matches('\u{feff}') != was.trim_start_matches('\u{feff}');
    writing.write(undo_dir, &plan, before.as_deref(), unix_seconds, written).map_err(|error| writing.take_back(error))
}

/// An import that is being written, and what of it is on the disk, so that a failure further on can take that back (`take_back`). The writes are in the order in which what is
/// written first is the least that can be lost or chosen by mistake: the copy of the config (nothing reads it), the look (nothing chooses it yet), the config (which chooses the look, and is
/// put back before the look is), and the record of the undo.
struct Writing<'a> {
    config: &'a Path,
    /// The folders that were made for it: they are taken away again, if they are empty, when the import is.
    folders: Vec<PathBuf>,
    /// The copy of the config as it was.
    copy: Option<PathBuf>,
    look: Option<LookWritten>,
    changed: Option<ConfigWritten>,
    /// The first copy that the writer of the config keeps beside it (`install::rewrite_keeping_first`), when the config's change is what made it.
    first_copy: Option<PathBuf>,
    /// Whether the import writes the config at all: one that leaves it as it is has no settings that a look written over another could be out of step with (`put_look`).
    changes_config: bool,
    /// What is kept on the disk of the look that is written over, until the import is kept (`put_look`, `settle_cut_off`).
    pending: Option<PathBuf>,
}

/// A look that an import wrote.
struct LookWritten {
    path: PathBuf,
    /// What was in its place (none: nothing was, and the look goes).
    was: Option<Vec<u8>>,
    /// The hash of what was written: a look is put back only while it is still that.
    wrote: String,
}

/// A config that an import changed.
struct ConfigWritten {
    /// What it held (none: there was no config, and the one that was made goes).
    was: Option<String>,
    /// The hash of what was written: a config is put back only while it is still that.
    wrote: String,
}

impl<'a> Writing<'a> {
    fn new(config: &'a Path) -> Writing<'a> {
        Writing { config, folders: Vec::new(), copy: None, look: None, changed: None, first_copy: None, changes_config: false, pending: None }
    }

    /// The writes of an import: `before` is the config as it was read, and each step is noted as it is done.
    fn write(&mut self, undo_dir: &Path, plan: &Plan, before: Option<&str>, unix_seconds: u64, written: &mut dyn FnMut()) -> Result<Applied, String> {
        // The places of the record and of a config that is not there yet are made before anything is changed: one that cannot be is found out with nothing to take back.
        self.make_folder(undo_dir)?;
        if before.is_none()
            && let Some(folder) = self.config.parent()
        {
            self.make_folder(folder)?;
        }
        // The config as it was, whatever it said, before anything else is written.
        let backup = match before {
            Some(text) => {
                let copy = backup_of(self.config, text.as_bytes(), unix_seconds)?;
                self.copy = Some(copy.clone());
                Some(copy)
            }
            None => None,
        };
        let (mut scheme_file, mut scheme_after, mut scheme_was) = (None, None, None);
        if let Some(scheme) = &plan.scheme {
            let (path, wrote) = self.put_look(undo_dir, scheme, before)?;
            // The colours that the look had, when this import wrote others over them: the undo puts them back.
            scheme_was = self.look.as_ref().and_then(|look| look.was.as_deref()).filter(|was| crate::sha256::hex(was) != wrote).and_then(|was| std::str::from_utf8(was).ok()).map(str::to_string);
            scheme_file = Some(path);
            scheme_after = Some(wrote);
        }
        written();
        let after = self.put_config(&plan.changes, before)?;
        let record = serde_json::json!({
            "config": self.config.to_string_lossy(),
            "backup": backup.as_deref().map(Path::to_string_lossy),
            "scheme_file": scheme_file.as_deref().map(Path::to_string_lossy),
            "scheme_after": scheme_after,
            "scheme_was": scheme_was,
            "after": crate::sha256::hex(&after),
        });
        crate::atomic_file::write(&undo_file(undo_dir), record.to_string().as_bytes(), crate::atomic_file::Mode::Usual)
            .map_err(|error| format!("cannot keep how to undo it: {}", crate::io_words::why(&error)))?;
        // The import is kept: what was put by for a stop in the middle of it is of no use now, and a note that stayed would be taken for the note of one that was cut off.
        if let Some(note) = &self.pending {
            let _ = remove_ours(note);
        }
        Ok(Applied { config: self.config.to_path_buf(), backup, scheme_file, scheme_id: plan.scheme.as_ref().map(|scheme| scheme.id.clone()) })
    }

    /// `dir` made, with the folders above it that are not there: the ones that this made are noted, to go again if they are empty when the import is taken back.
    fn make_folder(&mut self, dir: &Path) -> Result<(), String> {
        let missing = dir.ancestors().take_while(|folder| !folder.as_os_str().is_empty() && !folder.exists()).map(Path::to_path_buf);
        let missing: Vec<PathBuf> = missing.collect();
        let made = std::fs::create_dir_all(dir);
        self.folders.extend(missing);
        made.map_err(|error| crate::io_words::cannot("make", dir.display(), &crate::atomic_file::folder_cause(dir, error)))
    }

    /// The look, written over the one of the same name if there is one: where it is, and the hash of what was written. What was there is kept in memory first, to be put back; a look that cannot be
    /// read is not written over.
    ///
    /// A look that holds other colours is the one thing that an import writes over before the config is written, and an end of the process in between (a kill, the power) leaves the colours of
    /// this import under the settings that were chosen before it, with the colours that were there nowhere. A memory does not outlive the process, so what is needed to put them back is on the disk, whole, before the
    /// new look takes its place (`write_checked`: the new look is made first, and its place is taken after this has been kept); the next import or undo puts them back (`settle_cut_off`).
    fn put_look(&mut self, undo_dir: &Path, scheme: &SchemeFile, before: Option<&str>) -> Result<(PathBuf, String), String> {
        let dir = schemes_dir_of(self.config);
        self.make_folder(&dir)?;
        let path = dir.join(format!("{}.toml", scheme.id));
        let was = match std::fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(crate::io_words::cannot("read", path.display(), &error)),
        };
        let text = scheme.render();
        let wrote = crate::sha256::hex(text.as_bytes());
        let over = was.as_deref().filter(|old| self.changes_config && *old != text.as_bytes()).and_then(|old| std::str::from_utf8(old).ok());
        let written = match over {
            None => crate::atomic_file::write(&path, text.as_bytes(), crate::atomic_file::Mode::Usual).map_err(|error| crate::io_words::cannot("write", path.display(), &error)),
            Some(old) => {
                let note = serde_json::json!({
                    "config": self.config.to_string_lossy(),
                    "config_was": before.map(|text| crate::sha256::hex(text.as_bytes())),
                    "scheme_file": path.to_string_lossy(),
                    "scheme_wrote": wrote,
                    "scheme_was": old,
                });
                let (place, mut kept, mut told) = (pending_file(undo_dir), false, None);
                let result = crate::atomic_file::write_checked(&path, text.as_bytes(), crate::atomic_file::Mode::Usual, |_| {
                    crate::atomic_file::write(&place, note.to_string().as_bytes(), crate::atomic_file::Mode::Usual)
                        .inspect(|_| kept = true)
                        .inspect_err(|error| told = Some(crate::io_words::cannot("keep", place.display(), error)))
                });
                if kept {
                    self.pending = Some(place);
                }
                result.map_err(|error| told.unwrap_or_else(|| crate::io_words::cannot("write", path.display(), &error)))
            }
        };
        written?;
        self.look = Some(LookWritten { path: path.clone(), was, wrote: wrote.clone() });
        Ok((path, wrote))
    }

    /// The change of the config, made on the text that the copy was made of: the bytes that the config has now, which the record's hash is of.
    fn put_config(&mut self, changes: &[Change], before: Option<&str>) -> Result<Vec<u8>, String> {
        // What the writer of the config finds in the file while it is as it was read: a Windows reader drops the mark of UTF-8 in front of the text.
        let mut seen = before.map(str::to_string);
        if let Some(text) = seen.as_mut() {
            crate::os_fs::drop_text_mark(text);
        }
        // The writer keeps its copy beside the file that a link points to, when the config is a link.
        let first = crate::install::backup_path(&crate::os_fs::canonical(self.config).unwrap_or_else(|_| self.config.to_path_buf()));
        let had_first = std::fs::symlink_metadata(&first).is_ok();
        let (wrote, text) = save_unless_moved(self.config, changes, seen.as_deref())?;
        let Some(text) = text else {
            // The config says what the import says already: there is nothing to put back, and the record holds the config as it is.
            return std::fs::read(self.config).map_err(|error| crate::io_words::cannot("read", self.config.display(), &error));
        };
        let after = text.into_bytes();
        self.changed = Some(ConfigWritten { was: before.map(str::to_string), wrote: crate::sha256::hex(&after) });
        if !had_first && matches!(&wrote, crate::install::Wrote::Changed { backup: Some(copy) } if *copy == first) {
            self.first_copy = Some(first);
        }
        Ok(after)
    }

    /// Takes back what was written, as far as that is not to write over what somebody else wrote since, and says why the import failed: with what could not be taken back, where something could not.
    /// The config is put back first: it chooses the look, and a look that is taken away under a config that chooses it is one that is not there.
    fn take_back(&self, error: String) -> String {
        let mut left = Vec::new();
        let config_is_back = match self.changed.as_ref().map(|changed| self.put_config_back(changed)) {
            Some(Err(why)) => {
                left.push(format!("The settings file could not be put back: {why}."));
                false
            }
            _ => true,
        };
        if config_is_back {
            // The first copy that the change made is the config as it was, and with the config back there is nothing that it is a copy of.
            if let (Some(first), Some(was)) = (&self.first_copy, self.changed.as_ref().and_then(|changed| changed.was.as_deref()))
                && std::fs::read(first).is_ok_and(|held| held == was.as_bytes())
            {
                let _ = remove_ours(first);
            }
            let mut look_is_back = true;
            if let Some(look) = &self.look
                && let Err(why) = put_look_back(look)
            {
                look_is_back = false;
                left.push(format!("The look {} could not be put back: {why}.", crate::install::shown(&look.path)));
            }
            // What was kept for an import that is cut off goes with the look that it is of, once that is as it was: a look that stays is what the next import or undo puts back from it (`settle_cut_off`).
            if look_is_back && let Some(note) = &self.pending {
                let _ = remove_ours(note);
            }
            if let Some(copy) = &self.copy
                && let Err(error) = remove_ours(copy)
            {
                left.push(format!("The copy of the settings file in {} could not be taken away: {}.", crate::install::shown(copy), crate::io_words::why_at(copy, &error)));
            }
        } else {
            // The look is what the settings file chooses, and the copy is what it was: both stay, and are told. The settings file is not what a note of the look would say it was, and the note goes.
            if let Some(note) = &self.pending {
                let _ = remove_ours(note);
            }
            if let Some(look) = &self.look {
                left.push(format!("The look {} is left as it is: the settings file chooses it.", crate::install::shown(&look.path)));
            }
            if let Some(copy) = &self.copy {
                left.push(format!("The settings file as it was is kept in {}.", crate::install::shown(copy)));
            }
        }
        // The deepest first, whichever was made first, and only a folder that has nothing in it goes.
        let mut folders = self.folders.clone();
        folders.sort_by_key(|folder| std::cmp::Reverse(folder.components().count()));
        for folder in folders {
            let _ = std::fs::remove_dir(folder);
        }
        if left.is_empty() { error } else { format!("{error}. It could not all be taken back: {}", left.join(" ")) }
    }

    /// The config as it was, put back while it is what the import wrote: one that its person changed since is theirs and stays (the error says so).
    fn put_config_back(&self, changed: &ConfigWritten) -> Result<(), String> {
        let Some(was) = &changed.was else {
            // There was no config: the one that the import made goes, unless it has been used since.
            let gone = take_away_what_the_import_made(self.config, Some(&changed.wrote), || {})?;
            return if gone { Ok(()) } else { Err(format!("{} has been changed since the import made it, so it is left as it is", self.config.display())) };
        };
        crate::install::rewrite_keeping_first(self.config, |current| {
            if current.is_some_and(|current| is_what_the_import_left(current, Some(&changed.wrote))) {
                Ok(Some(was.clone()))
            } else {
                Err("has been changed since the import wrote it, so it is left as it is".into())
            }
        })
        .map(drop)
    }
}

/// `config_edit::save_in` for a config that was read and copied some moments ago: the same change, made only if the file still holds what that read found (`seen`), and the text that was
/// written (none where the config says what the change says already). A save of the person's in between does not wait for the turn (an editor has none), and a config that moved is not written
/// over: the copy of it would not be of what is replaced, and an undo would put that copy back over the save. The writer says so in its own words, and writes nothing.
fn save_unless_moved(config_file: &Path, changes: &[Change], seen: Option<&str>) -> Result<(crate::install::Wrote, Option<String>), String> {
    // A device or a folder is not a config: it is not written over.
    if let Ok(metadata) = std::fs::metadata(config_file)
        && !metadata.is_file()
    {
        return Err(format!("{} is not a file, so nothing is written to it", config_file.display()));
    }
    let mut wrote = None;
    let done = crate::install::rewrite_keeping_first(config_file, |current| {
        if current != seen {
            return Err("was changed by something else while Cursio was working on it, so nothing was written; say it again".into());
        }
        let template = crate::config::template();
        let text = current.unwrap_or(&template);
        let after = config_edit::apply(text, changes)?;
        // The mark of UTF-8 in front of the text is not a line of the file: a text that is the same but for it is not written.
        if after.trim_start_matches('\u{feff}') == text.trim_start_matches('\u{feff}') {
            return Ok(None);
        }
        wrote = Some(after.clone());
        Ok(Some(after))
    })?;
    Ok((done, wrote))
}

/// The look put back as it was before the import: what was in its place, or nothing, while the file is still what the import wrote.
fn put_look_back(look: &LookWritten) -> Result<(), String> {
    match std::fs::read(&look.path) {
        Ok(bytes) if crate::sha256::hex(&bytes) == look.wrote => {}
        Ok(_) => return Err("it has been changed since the import wrote it, so it is left as it is".into()),
        // A look that is gone is as good as put back.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(crate::io_words::why_at(&look.path, &error)),
    }
    match &look.was {
        Some(bytes) => crate::atomic_file::write(&look.path, bytes, crate::atomic_file::Mode::Usual).map_err(|error| crate::io_words::why_at(&look.path, &error)),
        None => remove_ours(&look.path).map_err(|error| crate::io_words::why_at(&look.path, &error)),
    }
}

/// Takes away a file that an import made: one that is gone already is as good as taken away. The copy of a config that is read only is read only too, and Windows will not take such a file away.
fn remove_ours(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        #[cfg(windows)]
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            let mut permissions = std::fs::metadata(path)?.permissions();
            // On Windows this clears the one mark that keeps the file from being taken away; it makes nothing writable by everybody, as it would on a Unix.
            #[allow(clippy::permissions_set_readonly_false)]
            {
                permissions.set_readonly(false);
            }
            std::fs::set_permissions(path, permissions)?;
            std::fs::remove_file(path)
        }
        other => other,
    }
}

/// A copy of the config's text, in a file of its own beside it, that nothing else has the name of.
fn backup_of(config_file: &Path, bytes: &[u8], unix_seconds: u64) -> Result<PathBuf, String> {
    use std::io::Write as _;
    let mut base = config_file.file_name().unwrap_or_default().to_os_string();
    base.push(format!(".cursio-backup-{}", stamp(unix_seconds)));
    for attempt in 0..100 {
        let mut name = base.clone();
        if attempt > 0 {
            name.push(format!("-{attempt}"));
        }
        let path = config_file.with_file_name(name);
        if path.exists() {
            continue;
        }
        // With the mode the config has, from its first moment: it may have a token in it.
        let mut file = crate::install::staging_file(&path, config_file).map_err(|error| crate::io_words::cannot("keep", path.display(), &error))?;
        if let Err(error) = file.write_all(bytes).and_then(|()| file.sync_all()) {
            // A copy that was cut short is no copy of the config as it was, and is not left to be taken for one.
            drop(file);
            let _ = std::fs::remove_file(&path);
            return Err(crate::io_words::cannot("keep", path.display(), &error));
        }
        return Ok(path);
    }
    Err("cannot find a name for the copy of the config".into())
}

/// Puts right an import that was cut off after it wrote a look over another look of the same name and before it wrote the config (the process was ended, the power went): what the import kept of the look that it was
/// to write over (`Writing::put_look`) is the colours that were there, and the settings that were chosen with them are the person's still. While the config is what the note says it was and the look is what the
/// note says the import wrote, the look is put back as it was and the note goes, and what is made next (an import said again, an undo) starts from what the person had. In any other state the note is
/// not to be believed: a config that is another by now was written by the import or by the person, and a look that is another is the person's; the note goes and nothing else is touched. A note of another
/// config than `config_asked` is not this one's. The turn of the config's folder is had first, as for every write of these files: a note of an import that another program is at work on is not one that was cut off.
/// What could not be put back stays in its note and is the error. Says what was put back.
fn settle_cut_off(undo_dir: &Path, config_asked: Option<&Path>) -> Result<Option<String>, String> {
    let place = pending_file(undo_dir);
    let Ok(text) = std::fs::read_to_string(&place) else {
        return Ok(None);
    };
    let note: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let word = |key: &str| note.get(key).and_then(|value| value.as_str());
    let (Some(config), Some(look), Some(wrote), Some(old)) = (word("config").map(PathBuf::from), word("scheme_file").map(PathBuf::from), word("scheme_wrote"), word("scheme_was")) else {
        // What is not a note of ours is not kept for anything.
        let _ = remove_ours(&place);
        return Ok(None);
    };
    if config_asked.is_some_and(|asked| asked != config) {
        return Ok(None);
    }
    let turn = crate::install::hold_for(&config, TURN_WAIT, |_| {});
    if turn.gave_up() {
        return Ok(None);
    }
    let config_now = match std::fs::read(&config) {
        Ok(bytes) => Some(crate::sha256::hex(&bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(crate::io_words::cannot("read", config.display(), &error)),
    };
    let mut said = None;
    if config_now.as_deref() == word("config_was") {
        match std::fs::read(&look) {
            Ok(bytes) if crate::sha256::hex(&bytes) == wrote => {
                crate::atomic_file::write(&look, old.as_bytes(), crate::atomic_file::Mode::Usual).map_err(|error| {
                    format!("cannot put the look {} back as it was before an import that was cut off, so nothing was written: {}", crate::install::shown(&look), crate::io_words::why_at(&look, &error))
                })?;
                said = Some(format!("An import that was cut off had written over the look {}; it is as it was.", crate::install::shown(&look)));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(crate::io_words::cannot("read", look.display(), &error)),
        }
    }
    let _ = remove_ours(&place);
    Ok(said)
}

/// Puts the config back as it was before the last import, and takes the look that came with it away (or puts back the look of the same name that it wrote over). A config that was
/// changed since is kept first, in a copy of its own. A look that cannot be read or taken away, or a record of the undo that cannot be taken away, is told after what was done, as the error. Where the
/// colours that the look had cannot be put back the record stays (marked, when it can be written, with the settings file back), and the undo said again puts them back and leaves the settings file as it is by then.
/// An import that was cut off after the last one that was kept is put right first (`settle_cut_off`), and told.
pub fn undo_in(undo_dir: &Path, unix_seconds: u64) -> Result<String, String> {
    let settled = settle_cut_off(undo_dir, None)?;
    let undone = undo_recorded(undo_dir, unix_seconds);
    match (settled, undone) {
        (None, undone) => undone,
        (Some(said), Ok(done)) => Ok(format!("{said} {done}")),
        // The error is the next sentence of what was said (`there is no import to undo` has no capital of its own).
        (Some(said), Err(error)) => {
            let mut letters = error.chars();
            let first: String = letters.next().into_iter().flat_map(char::to_uppercase).collect();
            Err(format!("{said} {first}{}", letters.as_str()))
        }
    }
}

/// `undo_in` for the import that its record is of.
fn undo_recorded(undo_dir: &Path, unix_seconds: u64) -> Result<String, String> {
    let record_path = undo_file(undo_dir);
    let record: serde_json::Value = std::fs::read_to_string(&record_path)
        // A record that is not there is no import to undo. One that is there and cannot be read (a program holds it) is told as that: it is not for the person to hear that nothing was imported.
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory => "there is no import to undo".to_string(),
            _ => crate::io_words::cannot("read", record_path.display(), &error),
        })
        .and_then(|text| serde_json::from_str(&text).map_err(|error| format!("what was kept for the undo cannot be read ({})", crate::io_words::json_place(&error))))?;
    let path_of = |key: &str| record.get(key).and_then(|value| value.as_str()).map(PathBuf::from);
    let config = path_of("config").ok_or("what was kept for the undo has no config")?;
    let after = record.get("after").and_then(|value| value.as_str()).map(str::to_string);
    let mut said = Vec::new();
    // What could not be taken away after the settings file was put back.
    let mut left = Vec::new();
    // Whether the colours that the look had before the import could not be put back: they are in this record alone.
    let mut colours_stuck = false;
    // Whether an undo that was said before put the settings file back and stopped at those colours (`colours_stuck` marks the record for it): what the person has saved in the file since is theirs, and is not put back over.
    let config_back = record.get("config_back").and_then(serde_json::Value::as_bool).unwrap_or(false);
    // Whether the settings file that is put back chooses the look of this import: the same file imported twice is one look (its id is the same), and what was there before the second import already named it.
    let mut still_chosen = false;
    match path_of("backup") {
        _ if config_back => {
            still_chosen = path_of("scheme_file").and_then(|file| file.file_stem().map(|id| id.to_string_lossy().into_owned())).is_some_and(|id| std::fs::read_to_string(&config).is_ok_and(|text| chooses_look(&text, &id)));
        }
        Some(backup) => {
            let text = std::fs::read_to_string(&backup).map_err(|error| crate::io_words::cannot("read", backup.display(), &error))?;
            still_chosen = path_of("scheme_file").and_then(|file| file.file_stem().map(|id| id.to_string_lossy().into_owned())).is_some_and(|id| chooses_look(&text, &id));
            // Whether the config was changed since the import is decided on the text that is replaced, inside the write: `install::rewrite` reads it under its turn and refuses
            // the write if it moves again. A look that was made before the copy was read could be older than the file by as long as that read took (b4550).
            let mut kept = None;
            let put_back = crate::install::rewrite(&config, |current| {
                // A config that is as it was already (an undo that could not be finished put it back, and is said again) has nothing to put back and nothing of anybody's to keep a copy of.
                if current.is_some_and(|current| current.trim_start_matches('\u{feff}') == text.trim_start_matches('\u{feff}')) {
                    return Ok(None);
                }
                if let Some(current) = current
                    && !is_what_the_import_left(current, after.as_deref())
                {
                    kept = Some(backup_of(&config, current.as_bytes(), unix_seconds + 1)?);
                }
                Ok(Some(text))
            });
            if let Err(problem) = put_back {
                // The copy of what the person saved is made before the file is written over, and a write that is refused (a program holds the file, or it is read only) did not replace it: the file still
                // has what the copy has, and a copy that stayed would be one more at every try, and in no words of the undo.
                let stuck = kept.as_deref().and_then(|copy| remove_ours(copy).err().map(|error| format!(" The copy of the settings file in {} could not be taken away: {}.", crate::install::shown(copy), crate::io_words::why_at(copy, &error))));
                return Err(format!("cannot put the settings file back: {problem}{}", stuck.unwrap_or_default()));
            }
            if let Some(kept) = kept {
                said.push(format!("The config had been changed since, and is kept in {}.", crate::install::shown(&kept)));
            }
            said.push(format!("{} is as it was.", crate::install::shown(&config)));
        }
        None => {
            // There was no config before: the one the import made goes, unless it has been used since.
            if take_away_what_the_import_made(&config, after.as_deref(), || {})? {
                said.push(format!("{} was made by the import, and is taken away.", crate::install::shown(&config)));
            } else {
                said.push(format!("{} was changed since the import, so it is left as it is.", crate::install::shown(&config)));
            }
        }
    }
    if let Some(file) = path_of("scheme_file") {
        // The look is the import's own file, and a person may have changed it since: it goes as it was written, which the record has the hash of (one from before that has none, and its
        // look goes as it did). A look that cannot be read is one that is not known, and it stays.
        let mut unread = None;
        let mut as_written = false;
        let changed = match record.get("scheme_after").and_then(|value| value.as_str()) {
            None => false,
            Some(wrote) => match std::fs::read(&file) {
                Ok(bytes) => {
                    as_written = crate::sha256::hex(&bytes) == wrote;
                    !as_written
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
                // A look that a program holds is not one that is changed: it stays, and is told as what it is.
                Err(error) => {
                    unread = Some(crate::io_words::why_at(&file, &error));
                    false
                }
            },
        };
        // What the look held before the import wrote other colours over it (a record from before that was kept has none).
        let before_it = record.get("scheme_was").and_then(|value| value.as_str());
        if changed {
            said.push(format!("The look {} was changed since the import, so it is left as it is.", crate::install::shown(&file)));
        } else if as_written && let Some(old) = before_it {
            // The look was there before the import, and the config that is back may choose it, or may not: either way the person had it, and has it back as it was.
            match crate::atomic_file::write(&file, old.as_bytes(), crate::atomic_file::Mode::Usual) {
                Ok(()) => said.push(format!("The look {} is as it was before the import.", crate::install::shown(&file))),
                Err(error) => {
                    left.push(format!("The look {} could not be put back: {}.", crate::install::shown(&file), crate::io_words::why_at(&file, &error)));
                    colours_stuck = true;
                }
            }
        } else if still_chosen {
            said.push(format!("The look {} is left as it is: the settings file that is back chooses it.", crate::install::shown(&file)));
        } else if let Some(why) = unread {
            left.push(format!("The look {} could not be read, so it is left as it is: {why}.", crate::install::shown(&file)));
        } else {
            match std::fs::remove_file(&file) {
                // A look that is gone already is as good as taken away.
                Ok(()) => said.push(format!("The look {} is taken away.", crate::install::shown(&file))),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => said.push(format!("The look {} is taken away.", crate::install::shown(&file))),
                Err(error) => left.push(format!("The look {} could not be taken away: {}.", crate::install::shown(&file), crate::io_words::why_at(&file, &error))),
            }
        }
    }
    // What was kept for the undo goes with it: one that stays would run the undo again, and say that it had put the settings file back once more. It stays, on purpose, where the colours that the look
    // had cannot be put back: they are in it and nowhere else, and the undo said again finds the settings file back and writes them.
    if colours_stuck {
        // The settings file is back, and the undo said again does not put it back once more. A record that cannot be written again is as it was: the undo said again then finds the file as it was put back, and leaves it.
        if !config_back
            && let Some(object) = record.as_object()
        {
            let mut marked = object.clone();
            marked.insert("config_back".to_string(), serde_json::Value::Bool(true));
            let _ = crate::atomic_file::write(&record_path, serde_json::Value::Object(marked).to_string().as_bytes(), crate::atomic_file::Mode::Usual);
        }
        left.push("What was kept for the undo stays, so that the undo said again puts the look back.".to_string());
    } else if let Err(error) = std::fs::remove_file(&record_path)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        left.push(format!("What was kept for the undo is still there ({}), so the undo would run again.", crate::io_words::why_at(&record_path, &error)));
    }
    if left.is_empty() {
        return Ok(said.join(" "));
    }
    // The settings file is back, and that is told with what is left: an undo with a look or its record behind is not one that is done.
    said.extend(left);
    Err(said.join(" "))
}

/// Whether the text of a config chooses the look `id`, by `theme` or by the look for a light or a dark system (`theme_light`, `theme_dark`): a word is read as `ThemeChoice::from_word` reads it,
/// trimmed and in any case. A text that is no TOML chooses none.
fn chooses_look(config: &str, id: &str) -> bool {
    let Ok(table) = toml::from_str::<toml::Table>(config.trim_start_matches('\u{feff}')) else {
        return false;
    };
    ["theme", "theme_light", "theme_dark"].iter().any(|key| table.get(*key).and_then(toml::Value::as_str).is_some_and(|word| word.trim().eq_ignore_ascii_case(id)))
}

/// Takes away the config that the import made when it is still what the import left, which `after` (the record's hash) is of: whether it went. The look and the removal are one step, as the write of the
/// branch that has a backup is (`install::rewrite`): under the turn of the folder (`install::hold`, which a save of Cursio's own waits for) the file is read, and read again just before it is removed, so that
/// a save of the person's in the moment between is not taken away with the rest (b4626: the two calls had all the time of a disk between them). `between` runs after the first look and before the second,
/// and a test makes it that save.
fn take_away_what_the_import_made(config: &Path, after: Option<&str>, between: impl FnOnce()) -> Result<bool, String> {
    let _turn = crate::install::hold(config);
    let left = || match std::fs::read(config) {
        Ok(bytes) => Ok(Some(crate::sha256::hex(&bytes)).as_deref() == after),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(after.is_none()),
        Err(error) => Err(crate::io_words::cannot("read", config.display(), &error)),
    };
    if !left()? {
        return Ok(false);
    }
    between();
    if !left()? {
        return Ok(false);
    }
    std::fs::remove_file(config).map_err(|error| crate::io_words::cannot("remove", config.display(), &error))?;
    Ok(true)
}

/// Whether `text` is the config exactly as the import left it, which `hash` (the record's `after`) is of. A Windows reads past the mark of UTF-8 that an editor puts in front
/// (`os_fs::read_text`), and the hash was made of the bytes with it.
fn is_what_the_import_left(text: &str, hash: Option<&str>) -> bool {
    hash.is_some_and(|hash| crate::sha256::hex(text.as_bytes()) == hash || crate::sha256::hex(format!("\u{feff}{text}").as_bytes()) == hash)
}

/// Whether there is an import to undo (the dialog asks; the command line just tries).
pub fn can_undo() -> bool {
    undo_file(&crate::config::data_dir()).is_file()
}

/// `apply_in` on the config Cursio reads, now.
pub fn apply(imported: &Imported) -> Result<Applied, String> {
    apply_in(&crate::config::config_path(), &crate::config::data_dir(), imported, now_seconds())
}

/// `undo_in` for the config Cursio reads.
pub fn undo() -> Result<String, String> {
    undo_in(&crate::config::data_dir(), now_seconds())
}

// ---- the command line -----------------------------------------------------------------------------------------------

/// The usage of the command: `{computer}` is the computer as the system names it (`usage`).
const USAGE: &str = "usage: cursio import                      which terminals left settings on {computer} (looks at which files exist, reads none)
       cursio import --from ghostty|wezterm|iterm|alacritty|terminal|wt [--file PATH] [--dry-run] [--json]
                              read that terminal's settings and bring them along: its font, size,
                              colours (as a look of Cursio's own, named \"Imported: ...\"), scrollback,
                              Option key, the cursor's shape and blink and, from Ghostty, the width of a cell and
                              thicker text; what is left behind is listed with the reason.
                              --dry-run reads and says, and writes nothing; --file reads that file
                              (a .itermcolors, a Ghostty theme, an Alacritty colour file) and not
                              the terminal's own. The settings file is copied to config.toml.cursio-backup-TIME first
       cursio import --undo       put the settings file back as it was before the last import
       cursio import --keys [--from tmux|zellij|kitty|herdr|wezterm|alacritty|ghostty|iterm] [--file PATH] [--json]
                              read the keys of the terminals that left a file of keys (tmux, zellij,
                              kitty, Herdr, WezTerm, Alacritty, Ghostty, iTerm2) and say what each comes to
                              in Cursio: the command it is for and the line of [keys] it would be, and for
                              a key with no command of Cursio's the reason. It writes nothing: the keys are
                               added by the button Add these keys of Settings, Appearance, Import
";

/// What the command says of itself, with the computer named as the system names it: `this Mac` on a Mac, `this PC` on Windows.
fn usage() -> String {
    USAGE.replace("{computer}", crate::os_words::system_words("this Mac"))
}

fn json_of(imported: &Imported, path: &Path) -> serde_json::Value {
    let plan = plan(imported);
    serde_json::json!({
        "source": imported.source.word(),
        "path": path.to_string_lossy(),
        "font": {
            "family": imported.font_family,
            "size": imported.font_size,
            "cell_width": imported.cell_width.map(CellWidth::word),
            "thicken": imported.thicken.map(|how| how.word()),
        },
        "colours": imported.colours.as_ref().map(|palette| serde_json::json!({
            "name": imported.scheme_name(),
            "id": plan.scheme.as_ref().map(|scheme| scheme.id.clone()),
            "foreground": hex(palette.fg),
            "background": hex(palette.bg),
            "ansi": palette.ansi.iter().map(|colour| hex(*colour)).collect::<Vec<_>>(),
        })),
        "scrollback": imported.scrollback,
        "option_as_meta": imported.option_as_meta,
        "option_key": imported.option_key.map(OptionKey::word),
        "copy_on_select": imported.copy_on_select,
        "extended_palette": imported.extended_palette,
        "padding": { "x": imported.padding_x, "y": imported.padding_y },
        "cursor": { "shape": imported.cursor_shape.map(CursorShapeSetting::word), "blink": imported.cursor_blink.map(CursorBlink::word), "blink_interval": imported.cursor_blink_interval },
        "keybinds": imported.keybinds_note,
        "skipped": imported.skipped.iter().map(|skipped| serde_json::json!({ "what": skipped.what, "why": skipped.why })).collect::<Vec<_>>(),
        "notes": imported.notes,
        "warnings": imported.warnings,
    })
}

/// A word of the file as the report says it: a space where a control character is. The words are another program's, and the report is printed to a
/// terminal: a line break in one (Lua says `\n` in a string) would cut its row in two, and an escape would be acted on there (a title set, a screen cleared).
fn plain(text: &str) -> String {
    text.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect()
}

/// The words of `cursio import --from X`.
pub fn report(imported: &Imported, path: &Path) -> String {
    let mut out = format!("{} ({})\n", imported.source.title(), crate::install::shown(path));
    let comes = imported.comes();
    if comes.is_empty() {
        out.push_str("  nothing in it comes along\n");
    } else {
        out.push_str("  comes along:\n");
        for (label, value) in comes {
            out.push_str(&format!("    {label:<15} {}\n", plain(&value)));
        }
    }
    if !imported.skipped.is_empty() || !imported.keybinds_note.is_empty() {
        out.push_str("  does not come along:\n");
        for skipped in &imported.skipped {
            out.push_str(&format!("    {}: {}\n", plain(&skipped.what), plain(&skipped.why)));
        }
        for note in &imported.keybinds_note {
            out.push_str(&format!("    {}\n", plain(note)));
        }
    }
    for note in &imported.notes {
        out.push_str(&format!("  note: {}\n", plain(note)));
    }
    for warning in &imported.warnings {
        out.push_str(&format!("  warning: {}\n", plain(warning)));
    }
    out
}

/// `cursio import ...`
pub fn command(args: &[String]) -> i32 {
    let mut from: Option<String> = None;
    let (mut file, mut dry, mut json, mut undo_it, mut keys) = (None::<PathBuf>, false, false, false, false);
    let mut words = args.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--from" => match words.next() {
                Some(name) => from = Some(name.clone()),
                None => {
                    eprintln!("cursio import: --from wants ghostty, wezterm, iterm, alacritty, terminal or wt (Windows Terminal)\n\n{}", usage());
                    return 2;
                }
            },
            "--file" => match words.next() {
                Some(path) => file = Some(PathBuf::from(path)),
                None => {
                    eprintln!("cursio import: --file wants a path\n\n{}", usage());
                    return 2;
                }
            },
            "--dry-run" => dry = true,
            "--json" => json = true,
            "--undo" => undo_it = true,
            "--keys" => keys = true,
            "--help" | "-h" => {
                print!("{}", usage());
                return 0;
            }
            other => {
                eprintln!("cursio import: unknown option {other}\n\n{}", usage());
                return 2;
            }
        }
    }
    if keys {
        if undo_it {
            eprintln!("cursio import: --keys only reads, so there is nothing for --undo to take back\n\n{}", usage());
            return 2;
        }
        let source = match from.as_deref().map(KeySource::from_word) {
            Some(None) => {
                eprintln!("cursio import: with --keys, --from wants tmux, zellij, kitty, herdr, wezterm, alacritty, ghostty or iterm\n\n{}", usage());
                return 2;
            }
            Some(Some(source)) => Some(source),
            None => None,
        };
        return keys_cli::command(source, file.as_deref(), json);
    }
    let from = match from.as_deref().map(Source::from_word) {
        Some(None) => {
            eprintln!("cursio import: --from wants ghostty, wezterm, iterm, alacritty, terminal or wt (Windows Terminal)\n\n{}", usage());
            return 2;
        }
        Some(Some(source)) => Some(source),
        None => None,
    };
    if undo_it {
        return match undo() {
            Ok(said) => {
                println!("{said}");
                0
            }
            Err(problem) => {
                eprintln!("cursio import: {problem}");
                1
            }
        };
    }
    let Some(source) = from else {
        let list = found();
        if json {
            let list: Vec<_> = list.iter().map(|found| serde_json::json!({ "source": found.source.word(), "path": found.path.to_string_lossy() })).collect();
            println!("{}", serde_json::Value::Array(list));
        } else if list.is_empty() {
            println!("no settings of another terminal were found (looked for Ghostty, WezTerm, iTerm2, Alacritty, Terminal.app and Windows Terminal)");
        } else {
            for found in &list {
                println!("{:<16} {}", found.source.title(), crate::install::shown(&found.path));
            }
            println!("\nNothing was read. `cursio import --from NAME --dry-run` says what would come along.");
        }
        return 0;
    };
    let Some(home) = crate::procinfo::home() else {
        eprintln!("cursio import: no home folder is known");
        return 1;
    };
    let path = match file.or_else(|| source.places_with(&home, xdg_config().as_deref(), &AppData::here(&home)).into_iter().find(|path| path.is_file())) {
        Some(path) => path,
        None => {
            eprintln!("cursio import: no settings of {} were found (--file PATH reads a file from another place)", source.title());
            return 1;
        }
    };
    let imported = match load(source, &path, &home) {
        Ok(imported) => imported,
        Err(problem) => {
            eprintln!("cursio import: {problem}");
            return 1;
        }
    };
    let applied = if dry {
        None
    } else {
        match apply(&imported) {
            Ok(applied) => Some(applied),
            Err(problem) => {
                eprintln!("cursio import: {problem}");
                if !json {
                    print!("{}", report(&imported, &path));
                }
                return 1;
            }
        }
    };
    if json {
        let mut value = json_of(&imported, &path);
        value["dry_run"] = serde_json::Value::Bool(dry);
        if let Some(applied) = &applied {
            value["applied"] = serde_json::json!({ "config": applied.config.to_string_lossy(), "backup": applied.backup.as_deref().map(Path::to_string_lossy), "scheme": applied.scheme_file.as_deref().map(Path::to_string_lossy) });
        }
        println!("{value}");
        return 0;
    }
    print!("{}", report(&imported, &path));
    match applied {
        None => println!("\nDry run: nothing was written."),
        Some(applied) => {
            println!("\nBrought along, into {}.", crate::install::shown(&applied.config));
            if let Some(backup) = &applied.backup {
                println!("The settings file as it was is kept in {}.", crate::install::shown(backup));
            }
            println!("`cursio import --undo` puts it back.");
        }
    }
    0
}

/// A folder of a test's own, empty.
#[cfg(test)]
pub(crate) fn tests_folder(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("import-{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn folder(name: &str) -> PathBuf {
        tests_folder(name)
    }

    #[test]
    fn a_look_that_came_from_another_terminal_is_a_theme_word_and_only_that_one() {
        use crate::config::ThemeChoice;
        let one = ThemeChoice::from_word("imported-ghostty-nord");
        assert!(matches!(one, ThemeChoice::Scheme("imported-ghostty-nord")), "{one:?}");
        assert_eq!(ThemeChoice::from_word(one.word()), one);
        assert_eq!(ThemeChoice::from_word("Imported-Ghostty-Nord"), one, "in any case");
        for bad in ["imported-", "imported-a/b", "imported-a b", "imported-é", &format!("imported-{}", "x".repeat(100))] {
            assert_eq!(ThemeChoice::from_word(bad), ThemeChoice::Auto, "{bad}");
        }
        let config = crate::config::Config::parse("theme = \"imported-iterm-solarized\"").unwrap();
        assert_eq!(config.theme, ThemeChoice::Scheme("imported-iterm-solarized"));
        // Room for so many, and no more: the words are kept for the whole run. (A list of the test's own: the real one is shared.)
        let mut known = Vec::new();
        let taken = (0..40).filter(|at| intern_in(&mut known, &format!("imported-bound-{at}"), 8).is_some()).count();
        assert_eq!(taken, 8);
        assert!(intern_in(&mut known, "imported-bound-3", 8).is_some(), "a word that is there is found when the list is full");
        assert_eq!(intern("imported-ghostty-nord"), intern("imported-ghostty-nord"));
    }

    #[test]
    fn a_colour_is_read_as_a_file_writes_it() {
        assert_eq!(colour("#1d1f21"), Some([0x1d, 0x1f, 0x21]));
        assert_eq!(colour("1D1F21"), Some([0x1d, 0x1f, 0x21]));
        assert_eq!(colour("0x1d1f21"), Some([0x1d, 0x1f, 0x21]));
        assert_eq!(colour("\"#fff\""), Some([255, 255, 255]));
        assert_eq!(colour("rgb:ff/00/80"), Some([255, 0, 128]));
        assert_eq!(colour("rgb:f/0/8"), Some([255, 0, 136]));
        assert_eq!(colour("rgb:ffff/0000/8000"), Some([255, 0, 128]));
        for bad in ["", "#", "#12", "#1234567", "red", "rgb:ff/00", "rgb:ff/00/80/11", "#gggggg", "\u{1f600}\u{1f600}\u{1f600}"] {
            assert_eq!(colour(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn contrast_is_what_the_web_counts() {
        assert!((contrast([0, 0, 0], [255, 255, 255]) - 21.0).abs() < 0.01);
        assert!((contrast([10, 20, 30], [10, 20, 30]) - 1.0).abs() < 1e-9);
        assert!(contrast([0x77, 0x77, 0x77], [0x80, 0x80, 0x80]) < 4.5);
    }

    #[test]
    fn colours_that_a_file_leaves_out_are_filled_in_and_counted() {
        let mut colours = Colours { bg: Some([0xff, 0xff, 0xff]), ..Colours::default() };
        colours.ansi[1] = Some([0xaa, 0, 0]);
        let (palette, filled) = colours.finish();
        // The text and 15 of the 16: the background was said.
        assert_eq!(filled, 16);
        assert_eq!(palette.ansi[1], [0xaa, 0, 0]);
        assert!(luminance(palette.fg) < 0.35, "the text stood in for a light background is dark");
        let dark = Colours { bg: Some([0, 0, 0]), ..Colours::default() };
        assert!(luminance(dark.finish().0.fg) > 0.35);
        assert!(!Colours::default().any());
    }

    #[test]
    fn a_poor_contrast_is_a_warning_and_not_a_refusal() {
        let mut imported = Imported::new(Source::Ghostty);
        imported.set_colours(Colours { fg: Some([0x77, 0x77, 0x77]), bg: Some([0x80, 0x80, 0x80]), ..Colours::default() });
        let imported = imported.finish();
        assert_eq!(imported.warnings.len(), 1, "{:?}", imported.warnings);
        assert!(imported.warnings[0].contains("4.5"));
        assert!(imported.colours.is_some());
        let mut good = Imported::new(Source::Ghostty);
        good.set_colours(Colours { fg: Some([0xff, 0xff, 0xff]), bg: Some([0, 0, 0]), ..Colours::default() });
        assert!(good.finish().warnings.is_empty());
    }

    #[test]
    fn a_look_is_written_and_read_back_the_same() {
        let mut colours = Colours { fg: Some([0xd8, 0xde, 0xe9]), bg: Some([0x2e, 0x34, 0x40]), ..Colours::default() };
        colours.ansi[4] = Some([0x81, 0xa1, 0xc1]);
        let mut imported = Imported::new(Source::Ghostty);
        imported.palette_name = Some("nord".into());
        imported.set_colours(colours);
        let plan = plan(&imported);
        let scheme = plan.scheme.unwrap();
        assert_eq!(scheme.id, "imported-ghostty-nord");
        assert_eq!(scheme.name, "Imported: Ghostty nord");
        let back = SchemeFile::parse(&scheme.id, &scheme.render()).unwrap();
        assert_eq!(back, scheme);
        assert!(!back.light);
        assert!(valid_id(&scheme.id));
    }

    #[test]
    fn a_look_file_that_is_wrong_says_how() {
        let good = SchemeFile::from_palette("imported-x-y".into(), "Imported: X".into(), &Colours { bg: Some([0, 0, 0]), ..Colours::default() }.finish().0);
        let text = good.render();
        assert!(SchemeFile::parse("imported-x-y", &text).is_ok());
        assert!(SchemeFile::parse("imported-x-y", &text.replace("family = \"dark\"", "family = \"grey\"")).unwrap_err().contains("grey"));
        assert!(text.contains("background = \"#000000\""), "{text}");
        assert!(SchemeFile::parse("imported-x-y", &text.replace("background = \"#000000\"", "background = \"banana\"")).is_err());
        assert!(SchemeFile::parse("imported-x-y", "name = 3").is_err());
        assert!(SchemeFile::parse("imported-x-y", &"x".repeat(20_000)).is_err());
        assert!(SchemeFile::parse("imported-x-y", "\u{0}\u{1}\u{2}").is_err());
    }

    #[test]
    fn what_is_not_an_id_of_a_look_is_not_found_by_the_folder() {
        for bad in ["dark", "imported-", "imported-UPPER", "imported-a/b", "imported-a b", "../imported-x", &format!("imported-{}", "x".repeat(80))] {
            assert!(!valid_id(bad), "{bad}");
        }
        assert!(valid_id("imported-wezterm-solarized-dark-2"));
        assert_eq!(scheme_id(Source::Iterm, Some("Solarized Dark!")), "imported-iterm-solarized-dark");
        assert_eq!(scheme_id(Source::Alacritty, None), "imported-alacritty-colours");
        // Mended to the new fact (b158): a name with no ASCII letter is the word `colours` and a hash of the name's bytes. It was
        // `imported-terminal-colours` for every such name, so the second of two of one terminal wrote over the first one's file
        // (`scheme_id_tests.rs`).
        assert_eq!(scheme_id(Source::Terminal, Some("\u{1f600}")), "imported-terminal-colours-f0443a34");
        assert!(valid_id(&scheme_id(Source::Ghostty, Some("../../etc/passwd"))));
        assert!(valid_id(&scheme_id(Source::Ghostty, Some(&"a".repeat(500)))));
    }

    #[test]
    fn the_looks_of_a_folder_are_read_and_a_broken_one_is_named() {
        let dir = folder("schemes");
        let scheme = SchemeFile::from_palette("imported-a-b".into(), "Imported: A B".into(), &Colours { bg: Some([0, 0, 0]), ..Colours::default() }.finish().0);
        std::fs::write(dir.join("imported-a-b.toml"), scheme.render()).unwrap();
        std::fs::write(dir.join("imported-broken.toml"), "name = 1").unwrap();
        std::fs::write(dir.join("notes.toml"), "x = 1").unwrap();
        std::fs::write(dir.join("imported-c.txt"), "x").unwrap();
        let (found, broken) = read_schemes(&dir);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "imported-a-b");
        assert_eq!(broken.len(), 1, "{broken:?}");
        assert!(read_schemes(&dir.join("none")).0.is_empty());
    }

    #[test]
    fn terminals_are_found_by_their_files_alone() {
        let home = folder("found");
        assert!(found_in(&home, None).is_empty());
        std::fs::create_dir_all(home.join(".config/ghostty")).unwrap();
        std::fs::write(home.join(".config/ghostty/config"), "font-size = 14").unwrap();
        std::fs::write(home.join(".wezterm.lua"), "return {}").unwrap();
        std::fs::create_dir_all(home.join("Library/Preferences")).unwrap();
        // A folder where a file is expected is not a file.
        std::fs::create_dir_all(home.join("Library/Preferences/com.googlecode.iterm2.plist")).unwrap();
        let list = found_in(&home, None);
        let words: Vec<_> = list.iter().map(|found| found.source.word()).collect();
        assert_eq!(words, ["ghostty", "wezterm"]);
        // XDG_CONFIG_HOME moves the folder that Ghostty and Alacritty keep theirs in.
        let xdg = home.join("elsewhere");
        std::fs::create_dir_all(xdg.join("alacritty")).unwrap();
        std::fs::write(xdg.join("alacritty/alacritty.toml"), "").unwrap();
        let words: Vec<_> = found_in(&home, Some(&xdg)).iter().map(|found| found.source.word()).collect();
        assert_eq!(words, ["wezterm", "alacritty"]);
        for source in Source::ALL {
            assert_eq!(Source::from_word(source.word()), Some(source));
        }
        assert_eq!(Source::from_word("iTerm2"), Some(Source::Iterm));
        assert_eq!(Source::from_word("kitty"), None);
    }

    #[test]
    fn the_time_is_a_file_name() {
        assert_eq!(stamp(0), "19700101-000000");
        assert_eq!(stamp(1_791_900_000), "20261013-140000");
        assert_eq!(stamp(951_782_400 + 86_399), "20000229-235959");
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(10_000), "10,000");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }

    fn typical() -> Imported {
        let mut imported = Imported::new(Source::Ghostty);
        imported.set_font("JetBrains Mono", Some(14.0));
        imported.set_scrollback(50_000);
        imported.option_as_meta = Some(true);
        imported.copy_on_select = Some(false);
        imported.palette_name = Some("nord".into());
        imported.set_colours(Colours { fg: Some([0xd8, 0xde, 0xe9]), bg: Some([0x2e, 0x34, 0x40]), ..Colours::default() });
        imported.finish()
    }

    #[test]
    fn an_import_is_written_with_the_config_kept_and_taken_back() {
        let dir = folder("apply");
        let config = dir.join("config.toml");
        let mine = "# my settings\ntheme = \"light\"  # I like it so\n\n[font]\nsize = 11\n";
        std::fs::write(&config, mine).unwrap();
        let data = dir.join("data");
        let applied = apply_in(&config, &data, &typical(), 1_791_900_000).unwrap();
        let backup = applied.backup.clone().unwrap();
        assert!(backup.to_string_lossy().ends_with("config.toml.cursio-backup-20261013-140000"), "{backup:?}");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), mine);
        let after = std::fs::read_to_string(&config).unwrap();
        assert!(after.starts_with("# my settings\n"), "{after}");
        assert!(after.contains("theme = \"imported-ghostty-nord\"  # I like it so"), "{after}");
        assert!(after.contains("size = 14") && after.contains("family = \"JetBrains Mono\""), "{after}");
        assert!(after.contains("scrollback = 50000") && after.contains("copy_on_select = false"), "{after}");
        let parsed = crate::config::Config::parse(&after).unwrap();
        assert_eq!((parsed.font.size, parsed.terminal.scrollback), (14.0, 50_000));
        let scheme_path = applied.scheme_file.clone().unwrap();
        assert!(scheme_path.ends_with("schemes/imported-ghostty-nord.toml"), "{scheme_path:?}");
        assert!(read_schemes(&dir.join("schemes")).0.iter().any(|file| file.id == "imported-ghostty-nord"));
        // A second import in the same second keeps its own copy.
        let second = backup_of(&config, b"x", 1_791_900_000).unwrap();
        assert_ne!(second, backup);
        // Undo: the config as it was, the look gone.
        let said = undo_in(&data, 1_791_900_100).unwrap();
        assert!(said.contains("is as it was"), "{said}");
        assert_eq!(std::fs::read_to_string(&config).unwrap(), mine);
        assert!(!scheme_path.exists());
        assert!(undo_in(&data, 0).unwrap_err().contains("no import"));
    }

    #[test]
    fn a_config_changed_after_the_import_is_kept_when_it_is_taken_back() {
        let dir = folder("undo-changed");
        let config = dir.join("config.toml");
        std::fs::write(&config, "[font]\nsize = 11\n").unwrap();
        let data = dir.join("data");
        apply_in(&config, &data, &typical(), 1_791_900_000).unwrap();
        let mut now = std::fs::read_to_string(&config).unwrap();
        now.push_str("\nglass = true\n");
        std::fs::write(&config, &now).unwrap();
        // When the copy of the changed config cannot be written, the config is not overwritten.
        for n in 0..100 {
            let suffix = if n == 0 { String::new() } else { format!("-{n}") };
            std::fs::write(dir.join(format!("config.toml.cursio-backup-20261013-140141{suffix}")), "full").unwrap();
        }
        assert!(undo_in(&data, 1_791_900_100).is_err());
        assert_eq!(std::fs::read_to_string(&config).unwrap(), now);
        let said = undo_in(&data, 1_791_900_200).unwrap();
        assert!(said.contains("had been changed since"), "{said}");
        assert_eq!(std::fs::read_to_string(&config).unwrap(), "[font]\nsize = 11\n");
        assert_eq!(std::fs::read_to_string(dir.join("config.toml.cursio-backup-20261013-140321")).unwrap(), now);
    }

    /// A config that was saved by Notepad after the import has a CR before each line end and, in the older Notepad, the mark of UTF-8 in front. Taking the import back keeps that edit whole
    /// in a copy of its own, with its line ends (the mark is the editor's and not the person's words, which `os_fs::read_text` reads past), and puts the config back as the very bytes it was.
    #[test]
    fn an_edit_saved_with_windows_line_ends_after_the_import_is_kept_when_it_is_taken_back() {
        let dir = folder("undo-crlf");
        let config = dir.join("config.toml");
        let mine = "[font]\r\nsize = 11\r\n";
        std::fs::write(&config, mine).unwrap();
        let data = dir.join("data");
        apply_in(&config, &data, &typical(), 1_791_900_000).unwrap();
        let imported = std::fs::read_to_string(&config).unwrap();
        let edited = format!("\u{feff}{}glass = true\r\n", imported.replace("\r\n", "\n").replace('\n', "\r\n"));
        std::fs::write(&config, &edited).unwrap();

        let said = undo_in(&data, 1_791_900_100).unwrap();
        assert!(said.contains("had been changed since"), "{said}");
        assert_eq!(std::fs::read(&config).unwrap(), mine.as_bytes(), "the config is the bytes it was before the import");
        let kept = std::fs::read(dir.join("config.toml.cursio-backup-20261013-140141")).expect("the edit is kept in a copy with the time of the undo in its name");
        let kept = String::from_utf8(kept).unwrap();
        assert_eq!(kept.trim_start_matches('\u{feff}'), edited.trim_start_matches('\u{feff}'), "what the person saved is kept whole, with its line ends");
        assert!(kept.ends_with("glass = true\r\n"), "the line that the person added is the last: {kept:?}");
    }

    #[test]
    fn with_no_config_there_is_none_to_put_back_and_the_one_made_goes() {
        let dir = folder("undo-new");
        let config = dir.join("config.toml");
        let data = dir.join("data");
        let applied = apply_in(&config, &data, &typical(), 1_791_900_000).unwrap();
        assert!(applied.backup.is_none());
        assert!(config.is_file());
        undo_in(&data, 0).unwrap();
        assert!(!config.exists());
    }

    #[test]
    fn nothing_that_came_is_nothing_written() {
        let dir = folder("nothing");
        let empty = Imported::new(Source::Alacritty).finish();
        assert!(empty.is_empty());
        let error = apply_in(&dir.join("config.toml"), &dir.join("data"), &empty, 0).unwrap_err();
        assert!(error.contains("nothing came"), "{error}");
        assert!(!dir.join("config.toml").exists());
        // A config that is not TOML is not touched, and no look is written beside it.
        let config = dir.join("bad.toml");
        std::fs::write(&config, "this is [not toml").unwrap();
        assert!(apply_in(&config, &dir.join("data"), &typical(), 0).is_err());
        assert_eq!(std::fs::read_to_string(&config).unwrap(), "this is [not toml");
        assert!(!dir.join("schemes").exists());
    }

    #[test]
    fn the_report_says_what_comes_and_what_does_not() {
        let mut imported = typical();
        imported.skip("keybind", "Cursio's keys are in Settings");
        imported.keybinds_note.push("12 key bindings".into());
        let report = report(&imported, Path::new("/tmp/x/config"));
        assert!(report.contains("comes along:") && report.contains("JetBrains Mono, 14 pt"), "{report}");
        assert!(report.contains("50,000 lines"), "{report}");
        assert!(report.contains("does not come along:") && report.contains("keybind: Cursio's keys"), "{report}");
        assert!(report.contains("12 key bindings"), "{report}");
        let value = json_of(&imported, Path::new("/tmp/x/config"));
        assert_eq!(value["source"], "ghostty");
        assert_eq!(value["colours"]["id"], "imported-ghostty-nord");
        assert_eq!(value["scrollback"], 50_000);
    }

    #[test]
    fn a_file_that_is_not_a_file_or_is_too_big_is_not_read() {
        let dir = folder("limits");
        assert!(read_limited(&dir, 100).unwrap_err().contains("not a file"));
        let big = dir.join("big");
        std::fs::write(&big, vec![b'a'; 1000]).unwrap();
        assert!(read_limited(&big, 999).unwrap_err().contains("more than"));
        assert_eq!(read_limited(&big, 1000).unwrap().len(), 1000);
        assert!(read_limited(&dir.join("none"), 10).is_err());
        let text = dir.join("bad-utf8");
        std::fs::write(&text, b"font-size = 12\n\xff\xfe\n").unwrap();
        assert!(read_text(&text).unwrap().contains("font-size = 12"));
    }
}

#[cfg(test)]
mod cluster_cut_tests;
#[cfg(test)]
mod scheme_id_tests;
#[cfg(test)]
mod name_cut_tests;
#[cfg(test)]
mod look_file_tests;
#[cfg(test)]
mod report_text_tests;
#[cfg(test)]
mod cursor_tests;
#[cfg(test)]
mod windows_places_tests;
#[cfg(test)]
mod windows_app_data_tests;
#[cfg(test)]
mod windows_boundary_tests;
#[cfg(test)]
mod own_files_tests;
#[cfg(test)]
mod disk_failure_tests;
#[cfg(all(test, unix))]
mod undo_look_tests;
#[cfg(test)]
mod scheme_undo_tests;
#[cfg(test)]
mod undo_stuck_tests;
#[cfg(test)]
mod palette_index_tests;
#[cfg(test)]
mod undo_race_tests;
#[cfg(test)]
pub(crate) mod keys_tests;
#[cfg(test)]
mod key_numbers_tests;
#[cfg(test)]
mod wide_tests;
#[cfg(test)]
mod cell_tests;

#[cfg(test)]
mod rex_text_tests;
#[cfg(test)]
mod palette_tests;
#[cfg(test)]
mod windows_terminal_tests;
#[cfg(test)]
mod padding_tests;
#[cfg(all(test, feature = "gui"))]
mod theme_file_tests;
#[cfg(test)]
mod vscode_tests;
#[cfg(test)]
mod json_shape_tests;
#[cfg(test)]
mod hostile_configs_tests;
#[cfg(test)]
mod odd_path_tests;

#[cfg(all(test, feature = "gui"))]
pub(crate) use windows_terminal::rollback_tests;
