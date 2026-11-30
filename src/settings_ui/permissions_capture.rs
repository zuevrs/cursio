//! The setup of the capture of the window in front (b2604), the second thing the page `macOS permissions` holds: a switch that is off, the key that takes the picture, then a second switch,
//! also off, for the words of the window. The leave to record the screen and the leave to read other apps are NOT said again here (they were two rows with the same standing and the same
//! button as `Screen Recording` and `Accessibility` of the card above, `pack_settings_same_thing_twice_1129`): the card above is the one place a leave is, and its sentences already say that
//! the window in front and the text of a captured window are what they are for. The key is the key of another shortcut's kind, refused as everywhere.
//!
//! Nothing is asked of the system by the page. The key is asked for with the system when the switch is on (`shell/window_capture_key.rs`), and is let go of when it is off.

use super::*;

/// The words that find the rows of the capture in a search, besides what they say.
const WORDS: &str = "capture window front picture screenshot app shortcut key attach draft thread screen recording permission macos";

/// The same for the rows of the words of the window.
const WORDS_OF_THE_WINDOW: &str = "capture window text words content accessibility read apps attach draft thread permission macos";

/// What the heading of the section says of it.
fn about() -> &'static str {
    tr!("A shortcut takes a picture of the window in front, of any app, and puts it on the line of the Thread you are in, with the name of the app and the title of the window, and the words it shows if you ask. Nothing is sent: you say what it is about.")
}

/// The title of the switch, which is also what another shortcut's message calls this one (`shortcut_name`).
fn switch_title() -> &'static str {
    tr!("Capture the window in front")
}

fn switch_detail() -> &'static str {
    tr!("Off until you switch it on. The picture waits in the field of your Thread until you send it; a short tone says it is taken where Notifications has a sound on")
}

fn key_title() -> &'static str {
    tr!("Choose the key")
}

fn key_detail() -> &'static str {
    tr!("Press it in any app to take the window that is in front")
}

fn text_title() -> &'static str {
    tr!("Take the words of the window too")
}

fn text_detail() -> &'static str {
    tr!("Off until you switch it on. What the window shows goes along as text, for the agent to read; fields for passwords are left out")
}

/// What a search is given of the section: the rows, as they are drawn (`searchable_of` is the rows that `items` draws, and a test holds the two to it).
pub(super) fn capture_searchable() -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
    vec![
        (switch_title(), switch_detail().to_string(), WORDS, None),
        (key_title(), key_detail().to_string(), WORDS, None),
        (text_title(), text_detail().to_string(), WORDS_OF_THE_WINDOW, None),
    ]
}

impl SettingsView {
    /// The heading, its sentence and the three rows: the switch, the key, then the switch of the words. The key may be chosen before a switch is pressed (the first press of the key,
    /// with the switch on and no leave, says where to go: the leaves are the card above's).
    pub(super) fn capture_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        // The key is the key well, as the shortcuts of the Keyboard page have it, with what it says under it while the key is being recorded.
        let key = self.row_told(key_title(), self.shortcut_detail(Shortcut::Capture, key_detail()), WORDS, self.shortcut(Shortcut::Capture, cx));
        vec![
            Item::Heading(tr!("Window capture")),
            Item::About(about()),
            self.row(switch_title(), switch_detail(), WORDS, self.switch("capture-window", self.config.capture.enabled, Pick::CaptureWindow, cx)),
            key,
            self.row(text_title(), text_detail(), WORDS_OF_THE_WINDOW, self.switch("capture-text", self.config.capture.text, Pick::CaptureText, cx)),
        ]
    }

    /// The line of the dump that scripts read: whether the capture is on, the key it has and whether the words of the window go along.
    pub(super) fn capture_line(&self) -> String {
        let capture = &self.config.capture;
        let word = |on: bool| if on { "on" } else { "off" };
        format!("  capture: {}, key {}, text {}\n", word(capture.enabled), describe_key(!capture.key.trim().is_empty(), &capture.key), word(capture.text))
    }
}
