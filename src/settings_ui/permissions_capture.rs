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

/// The title of the switch; the key's own name on the Keyboard page (`shortcut_name`) says it in full.
fn switch_title() -> &'static str {
    tr!("Capture window")
}

fn switch_detail() -> &'static str {
    tr!("The picture waits in your Thread's field until you send it")
}

fn key_title() -> &'static str {
    tr!("Choose the key")
}

fn key_detail() -> &'static str {
    tr!("Press it in any app to take the window that is in front")
}

fn text_title() -> &'static str {
    tr!("Include text")
}

fn text_detail() -> &'static str {
    tr!("Sends what the window shows as text; password fields are left out")
}

/// What a search is given of the section: the rows, as they are drawn (`searchable_of` is the rows that `items` draws, and a test holds the two to it).
pub(super) fn capture_searchable(enabled: bool) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
    let mut rows = vec![(switch_title(), switch_detail().to_string(), WORDS, None)];
    if enabled {
        rows.push((key_title(), key_detail().to_string(), WORDS, None));
        rows.push((text_title(), text_detail().to_string(), WORDS_OF_THE_WINDOW, None));
    }
    rows
}

impl SettingsView {
    /// The group `Window capture`: the switch and, while it is on, the key and the switch of the words. The key and the words are of the capture and mean nothing while it is off, so they are not
    /// drawn then (a row that the switch turns on is never dimmed). The key is the key well, as the shortcuts of the Keyboard page have it, with what it says under it while the key is being recorded.
    pub(super) fn capture_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let enabled = self.config.capture.enabled;
        let mut rows = vec![self.calm_told(
            switch_title(),
            Some((switch_detail().to_string(), theme.text_dim)),
            WORDS,
            self.switch("capture-window", enabled, Pick::CaptureWindow, cx),
        )];
        if enabled {
            let key = self.shortcut_detail(Shortcut::Capture, key_detail()).map(|(words, ink)| (words.to_string(), ink));
            rows.push(self.calm_told(key_title(), key, WORDS, self.shortcut(Shortcut::Capture, cx)));
            rows.push(self.calm_told(
                text_title(),
                Some((text_detail().to_string(), theme.text_dim)),
                WORDS_OF_THE_WINDOW,
                self.switch("capture-text", self.config.capture.text, Pick::CaptureText, cx),
            ));
        }
        self.calm_group(calm::Group { title: tr_const!("Window capture") }, rows)
    }

    /// The line of the dump that scripts read: whether the capture is on, the key it has and whether the words of the window go along.
    pub(super) fn capture_line(&self) -> String {
        let capture = &self.config.capture;
        let word = |on: bool| if on { "on" } else { "off" };
        format!("  capture: {}, key {}, text {}\n", word(capture.enabled), describe_key(!capture.key.trim().is_empty(), &capture.key), word(capture.text))
    }
}
