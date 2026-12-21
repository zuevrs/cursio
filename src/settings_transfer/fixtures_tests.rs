//! Settings made up for the tests of this folder: two people's `config.toml`, one on a Mac and one on Windows, with every kind of thing that must not travel placed in them on purpose: inside tables
//! that the list does not name, inside tables that it does (nested a level deeper), and as values that a setting of the list could never take. Each of them carries the word `SENTINEL`, so a test
//! finds a thing that got out by searching the file that was made. None of them is a real folder, key, program or name: every path and command here is inert, and no test runs or opens one.
//! The shortcuts that are carried are keys that no command has by default on either kind of computer (Shift-Command-Y and Shift-Control-Y, Option or Alt with a letter), so that a test about a key
//! that another command has makes the meeting on purpose.

/// What no file made from these may contain.
pub const SENTINEL: &str = "SENTINEL";

/// The settings of a person on a Mac.
pub const MAC: &str = r#"# my settings
theme = "Nord"
theme_light = "solarized-light"
theme_dark = "my-own-look-SENTINEL"
interface_style = "glass"
glass = true
glass_amount = 2
pane_glass = true
animation_style = "natural"
agent_icons = "colour"
density = "compact"
ui_scale = 110
tabs = "vertical"
tabs_side = "right"
tabs_hide = "auto"
list_rows = "with_model"
chrome = "hover"
language = "ru"

editor = "/Users/example/bin/SENTINEL-editor"
api_key = "SENTINEL-key-0000"
folders = ["/Users/example/SENTINEL-project"]
a_setting_of_a_later_cursio = "SENTINEL-later"

[font]
family = "JetBrains Mono"
size = 13.5
line_height = 1.4
ligatures = true
fallback = ["Menlo", "SENTINEL-fallback"]

[font.extra]
path = "/Users/example/SENTINEL-fonts/x.ttf"

[terminal]
cursor_shape = "bar"
cursor_blink = "on"
copy_on_select = true
option_as_meta = true
scrollback = 20000
shell = "/bin/zsh -c SENTINEL-program"
history_file = "/Users/example/.SENTINEL_history"

[terminal.env]
TOKEN = "SENTINEL-token"

[[agents]]
name = "example"
command = "SENTINEL-agent-command"

[[key_run]]
key = "cmd-shift-r"
run = "SENTINEL-run-script"

[computers.laptop]
host = "SENTINEL-host.example"
user = "SENTINEL-user"

[keys]
next-tab = ["cmd-shift-y"]
split-right = "alt-shift-y"
tab-1 = ["alt-j"]
send-ctrl-u = "ctrl-u"
quit = ["cmd-q"]
zoom-pane = ["prefix z"]
find = ["ctrl-a>f"]
new-thread = ["double-cmd"]
find-previous = []
"#;

/// The settings of a person on Windows.
pub const WINDOWS: &str = r#"theme = "auto"
theme_dark = "tokyo-night"
density = "comfortable"
ui_scale = 100

[font]
family = "Cascadia Code"
size = 12
ligatures = false

[terminal]
cursor_shape = "block"
cursor_blink = "off"
copy_on_select = false
scrollback = 10000
token = "SENTINEL-token"

[keys]
next-tab = ["ctrl-shift-y", "alt-k"]
new-tab = ["cmd-t"]
find-next = "alt-l"
"#;

/// A file as Cursio on a PC writes one, with the font of that PC and keys that are pressed with Control there. Every value is one that the list takes.
pub const WINDOWS_EXPORT: &str = r#"format = "cursio-settings"
version = 1
from = "windows"

[appearance]
theme = "auto"
density = "comfortable"
ui_scale = 105

[terminal]
font_family = "Cascadia Mono"
font_size = 12
cursor_shape = "block"
scrollback = 10000

[keys]
next-tab = ["primary-shift-]"]
split-right = ["primary-shift-d"]
"#;

/// A file that was written, or changed, by hand: Windows folders and programs where a value of the list could never be one, a shortcut in the words of the Windows key, a table of computers and a list
/// of agents. Every path here is inert: none exists, and no test opens or runs one.
pub const BY_HAND: &str = r#"format = "cursio-settings"
version = 1
from = "windows"

[appearance]
density = "comfortable"
theme_dark = 'C:\Users\sample\SENTINEL-look'
ui_scale = 9000

[terminal]
font_family = 'C:\Windows\Fonts\SENTINEL.ttf'
shell = 'C:\Windows\System32\SENTINEL.exe'
scrollback = 20000

[keys]
quit = ["primary-q"]
new-tab = ["cmd-t"]

[computers.laptop]
host = "SENTINEL-host.example"

[[agents]]
name = "x"
command = "SENTINEL-agent-command"
"#;

/// A file of the settings of `from` (`mac` or `windows`) that says `rest` under its heading.
pub fn headed(rest: &str, from: &str) -> String {
    format!("format = \"cursio-settings\"\nversion = 1\nfrom = \"{from}\"\n{rest}")
}

/// What `headed` makes, read.
pub fn doc_text(rest: &str, from: &str) -> super::file::Document {
    super::file::read(&headed(rest, from)).expect("a file that reads")
}

/// The file that all of `config` that may travel makes on `from`, read: what a person who exported everything would hand over.
pub fn doc_of(config: &str, from: super::Platform) -> super::file::Document {
    let made = super::file::export(Some(config), from, &super::allow::Section::ALL).expect("exports");
    super::file::read(&made.text).expect("what was exported reads")
}

/// A settings file and the folder of the way back, in a folder of their own that goes with the test.
pub struct Place {
    pub config: std::path::PathBuf,
    pub data: std::path::PathBuf,
}

impl Place {
    pub fn new(config: Option<&str>) -> Place {
        let dir = crate::testkit::scratch::fresh("settings-transfer");
        let place = Place { config: dir.join("home").join("config.toml"), data: dir.join("data") };
        std::fs::create_dir_all(place.config.parent().unwrap()).unwrap();
        if let Some(text) = config {
            std::fs::write(&place.config, text).unwrap();
        }
        place
    }

    /// The file now; none when there is none.
    pub fn text(&self) -> Option<String> {
        std::fs::read_to_string(&self.config).ok()
    }

    /// The file as the person's own editor would leave it after a change of theirs.
    pub fn edit(&self, change: impl FnOnce(String) -> String) {
        let now = self.text().unwrap_or_default();
        std::fs::write(&self.config, change(now)).unwrap();
    }
}

/// A file that is made read only, and writable again when this goes, so that a test that fails does not leave a file that cannot be cleaned away.
pub struct ReadOnly(std::path::PathBuf);

impl ReadOnly {
    pub fn on(file: &std::path::Path) -> ReadOnly {
        crate::os_fs::set_mode(file, 0o444).expect("the file is made read only");
        ReadOnly(file.to_path_buf())
    }

    /// The person makes it writable: what a refusal for it says to do.
    pub fn off(&self) {
        crate::os_fs::set_mode(&self.0, 0o644).expect("the file is made writable");
    }
}

impl Drop for ReadOnly {
    fn drop(&mut self) {
        let _ = crate::os_fs::set_mode(&self.0, 0o644);
    }
}

thread_local! {
    /// What a test makes happen on this thread once the way back of a transfer is kept and before its file is replaced (`when_the_way_back_is_kept`).
    static WHEN_KEPT: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(None) };
}

/// Makes `what` happen, once, on this thread, in the moment of a transfer between the way back being kept and the file being replaced: what another program can do there, with no wait that a clock decides (an agent that saves its own settings, a
/// scanner that opens the record that was just kept). A transfer that is refused before that moment does nothing of it (`was_reached`).
pub fn when_the_way_back_is_kept(what: impl FnOnce() + 'static) {
    WHEN_KEPT.with(|slot| *slot.borrow_mut() = Some(Box::new(what)));
}

/// What `apply::apply_in` calls in that moment: does what was set, if anything, once.
pub fn the_way_back_is_kept() {
    let what = WHEN_KEPT.with(|slot| slot.borrow_mut().take());
    if let Some(what) = what {
        what();
    }
}

/// Whether what was set was done: one that no transfer reached shows nothing, and is taken off so that it does not wait for whatever comes next.
pub fn was_reached() -> bool {
    WHEN_KEPT.with(|slot| slot.borrow_mut().take()).is_none()
}
