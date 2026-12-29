//! What a pane does while its size is being changed, as `[terminal]` says it: `resize_anchors_bottom`, `resize_slides_rows` and `resize_rewrap`.
//!
//! This is the part the file and Settings know about. The arithmetic and the little state that carry it out are the window's (`view::resize_glide`),
//! and with all three off a pane takes a new size on the frame it is given it, as it always did.

use crate::config::TerminalConfig;

/// What happens to the text when a change of width makes it wrap in other places.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResizeRewrap {
    /// The text wraps in its new places on the frame the width changes, as it always did.
    Off,
    /// While a divider or the edge of the window is moved the grid takes a new width a few times a second and not on every frame, and each time the
    /// old lines dissolve into the new ones instead of jumping.
    #[default]
    CrossFade,
}

impl ResizeRewrap {
    /// The two, in the order the setting lists them (the tests walk them; the page draws its own two).
    #[cfg(any(test, test_support))]
    pub const ALL: [ResizeRewrap; 2] = [ResizeRewrap::Off, ResizeRewrap::CrossFade];

    /// The setting a word names, in any case; what is not one is none. `true` and `false` are read as the switch they were.
    pub fn from_word(word: &str) -> Option<ResizeRewrap> {
        match word.trim().to_ascii_lowercase().replace(['_', ' '], "-").as_str() {
            "off" | "none" | "no" | "false" => Some(ResizeRewrap::Off),
            "cross-fade" | "crossfade" | "fade" | "dissolve" | "on" | "yes" | "true" => Some(ResizeRewrap::CrossFade),
            _ => None,
        }
    }

    /// How the file says it; only the tests ask, so it is built for them alone.
    #[cfg(any(test, test_support))]
    pub fn word(self) -> &'static str {
        match self {
            ResizeRewrap::Off => "off",
            ResizeRewrap::CrossFade => "cross-fade",
        }
    }
}

/// The three keys of `[terminal]` that are about a resize, as the window hands them to each pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResizeLook {
    /// `resize_anchors_bottom`: the last line of the screen stays where it is against the lower edge while the pane's height changes, and the
    /// history comes into view or goes out at the top, instead of the screen jumping by a row.
    pub anchors: bool,
    /// `resize_slides_rows`: where the rows that a change of height adds or takes away do move the lines, they glide to their new places in
    /// about a tenth of a second instead of jumping.
    pub slides: bool,
    /// `resize_rewrap`: what a change of width does to the text.
    pub rewrap: ResizeRewrap,
}

impl ResizeLook {
    /// A pane that was never told anything: nothing is smoothed, whatever the system says about motion.
    pub const OFF: ResizeLook = ResizeLook { anchors: false, slides: false, rewrap: ResizeRewrap::Off };

    /// What the config says. A file that says nothing anchors the bottom and dissolves a re-wrap, and leaves the rows alone.
    pub fn of(terminal: &TerminalConfig) -> ResizeLook {
        ResizeLook { anchors: terminal.resize_anchors_bottom, slides: terminal.resize_slides_rows, rewrap: terminal.resize_rewrap }
    }

    /// Whether any of the three is on (the tests ask; the window reads each of the three).
    #[cfg(any(test, test_support))]
    pub fn any(self) -> bool {
        self.anchors || self.slides || self.rewrap != ResizeRewrap::Off
    }
}

impl Default for ResizeLook {
    fn default() -> Self {
        ResizeLook::OFF
    }
}
