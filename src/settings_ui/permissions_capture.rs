//! The setup of the capture of the window in front (b2604), the second thing the page `macOS permissions` holds: a switch that is off, and under it the two steps that make the
//! shortcut work. Step 1 is the leave to record the screen, which is the row `Screen Recording` above said again where it is wanted (the same standing, the same button that asks
//! and opens the pane); step 2 is the key, with the keys of another shortcut refused as everywhere. Accessibility is not a step here: it is wanted only for the words of the window
//! (`window_capture` reads them when that is switched on), and has its own row.
//!
//! Nothing is asked of the system by the page. The key is asked for with the system when the switch is on (`shell/window_capture_key.rs`), and is let go of when it is off.

use super::permissions_page::Permission;
use super::*;

/// The words that find the rows of the capture in a search, besides what they say.
const WORDS: &str = "capture window front picture screenshot app shortcut key attach draft thread screen recording permission macos";

/// What the heading of the section says of it.
fn about() -> &'static str {
    tr!("A shortcut takes a picture of the window in front, of any app, and puts it on the line of the Thread you are in, with the name of the app and the title of the window. Nothing is sent: you say what it is about.")
}

/// The title of the switch, which is also what another shortcut's message calls this one (`shortcut_name`).
fn switch_title() -> &'static str {
    tr!("Capture the window in front")
}

fn switch_detail() -> &'static str {
    tr!("Off until you switch it on. The picture waits in the field of your Thread until you send it")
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

/// What a search is given of the section: the three rows, as they are drawn (`searchable_of` is the rows that `items` draws, and a test holds the two to it).
pub(super) fn capture_searchable() -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
    vec![
        (switch_title(), switch_detail().to_string(), WORDS, None),
        (step_one_title(), step_one_detail().to_string(), WORDS, None),
        (step_two_title(), step_two_detail().to_string(), WORDS, None),
    ]
}

impl SettingsView {
    /// The heading, its sentence and the three rows: the switch, step 1 and step 2. The steps are always there: they are what to do, and a person may do them before the switch is
    /// pressed (the first press of the key, with the switch on and no leave, says where to go).
    pub(super) fn capture_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        // Step 2 is the key well, as the shortcuts of the Keyboard page have it, with what it says under it while the key is being recorded.
        let key = self.row_told(step_two_title(), self.shortcut_detail(Shortcut::Capture, step_two_detail()), WORDS, self.shortcut(Shortcut::Capture, cx));
        vec![
            Item::Heading(tr!("Window capture")),
            Item::About(about()),
            self.row(switch_title(), switch_detail(), WORDS, self.switch("capture-window", self.config.capture.enabled, Pick::CaptureWindow, cx)),
            self.row(step_one_title(), step_one_detail(), WORDS, self.standing_and_button(Permission::ScreenRecording, "capture-screen", cx)),
            key,
        ]
    }

    /// The line of the dump that scripts read: whether the capture is on and the key it has.
    pub(super) fn capture_line(&self) -> String {
        let capture = &self.config.capture;
        format!("  capture: {}, key {}\n", if capture.enabled { "on" } else { "off" }, describe_key(!capture.key.trim().is_empty(), &capture.key))
    }
}
