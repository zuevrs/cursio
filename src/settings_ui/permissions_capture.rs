//! The setup of the capture of the window in front (b2604), the second thing the page `macOS permissions` holds: a switch that is off, and under it the two steps that make the
//! shortcut work, then a second switch, also off, for the words of the window, with the one step that it needs. Step 1 is the leave to record the screen, which is the row `Screen
//! Recording` above said again where it is wanted (the same standing, the same button that asks and opens the pane); step 2 is the key, with the keys of another shortcut refused as
//! everywhere. Accessibility is wanted only for the words of the window, so it is the step of that switch and not of the capture.
//!
//! Nothing is asked of the system by the page. The key is asked for with the system when the switch is on (`shell/window_capture_key.rs`), and is let go of when it is off.

use super::permissions_page::Permission;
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

fn step_one_title() -> &'static str {
    tr!("1. Let Cursio record the screen")
}

fn step_one_detail() -> &'static str {
    tr!("Screen Recording, in System Settings: without it there is no picture")
}

fn step_two_title() -> &'static str {
    tr!("2. Choose the key")
}

fn step_two_detail() -> &'static str {
    tr!("Press it in any app to take the window that is in front")
}

fn text_title() -> &'static str {
    tr!("Take the words of the window too")
}

fn text_detail() -> &'static str {
    tr!("Off until you switch it on. What the window shows goes along as text, for the agent to read; fields for passwords are left out")
}

fn access_title() -> &'static str {
    tr!("Let Cursio read other apps")
}

fn access_detail() -> &'static str {
    tr!("Accessibility, in System Settings: without it only the picture goes")
}

/// What a search is given of the section: the rows, as they are drawn (`searchable_of` is the rows that `items` draws, and a test holds the two to it).
pub(super) fn capture_searchable() -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
    vec![
        (switch_title(), switch_detail().to_string(), WORDS, None),
        (step_one_title(), step_one_detail().to_string(), WORDS, None),
        (step_two_title(), step_two_detail().to_string(), WORDS, None),
        (text_title(), text_detail().to_string(), WORDS_OF_THE_WINDOW, None),
        (access_title(), access_detail().to_string(), WORDS_OF_THE_WINDOW, None),
    ]
}

impl SettingsView {
    /// The heading, its sentence and the five rows: the switch, step 1 and step 2, then the switch of the words and its step. The steps are always there: they are what to do,
    /// and a person may do them before a switch is pressed (the first press of the key, with the switch on and no leave, says where to go).
    pub(super) fn capture_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        // Step 2 is the key well, as the shortcuts of the Keyboard page have it, with what it says under it while the key is being recorded.
        let key = self.row_told(step_two_title(), self.shortcut_detail(Shortcut::Capture, step_two_detail()), WORDS, self.shortcut(Shortcut::Capture, cx));
        vec![
            Item::Heading(tr!("Window capture")),
            Item::About(about()),
            self.row(switch_title(), switch_detail(), WORDS, self.switch("capture-window", self.config.capture.enabled, Pick::CaptureWindow, cx)),
            self.row(step_one_title(), step_one_detail(), WORDS, self.standing_and_button(Permission::ScreenRecording, "capture-screen", cx)),
            key,
            self.row(text_title(), text_detail(), WORDS_OF_THE_WINDOW, self.switch("capture-text", self.config.capture.text, Pick::CaptureText, cx)),
            self.row(access_title(), access_detail(), WORDS_OF_THE_WINDOW, self.standing_and_button(Permission::Accessibility, "capture-text-access", cx)),
        ]
    }

    /// The line of the dump that scripts read: whether the capture is on, the key it has and whether the words of the window go along.
    pub(super) fn capture_line(&self) -> String {
        let capture = &self.config.capture;
        let word = |on: bool| if on { "on" } else { "off" };
        format!("  capture: {}, key {}, text {}\n", word(capture.enabled), describe_key(!capture.key.trim().is_empty(), &capture.key), word(capture.text))
    }
}
