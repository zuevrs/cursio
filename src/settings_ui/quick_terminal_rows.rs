//! The rows of the Quick Terminal on the Keyboard page (the panel itself is `quick_terminal.rs`): the switch, a row of the keys that work from any app, and while it is on, in a fold of their own, the key that shows
//! the panel, the screen it comes up on, the edge it is pinned to, how much of the screen it takes (a stepper for the width and one for the height), and the two choices of when it goes
//! away. The panel is a Mac's, so every title here is in `mac_only::ABSENT`: a Windows page draws none of them and its search never finds them.
//!
//! The switch is off at the start, with no key: nothing is registered with the system and no panel can come up until a person turns it on (the palette's `Show Quick Terminal` turns it
//! on too, being asked for by name). The percents the steppers show are what the panel takes now: the file may say none of them, and the edge then gives its own.

use super::*;
use crate::config::{QuickDisplay, QuickEdge};
use crate::quick_terminal;

/// What a press of an arrow on a share moves it by, in percent.
const STEP: u32 = 5;

pub(super) const SWITCH_WORDS: &str = "quick terminal quake dropdown drop-down panel floating pop-up popup hotkey global over every app shell";
pub(super) const KEY_WORDS: &str = "hotkey global quick terminal quake dropdown show hide toggle panel";
pub(super) const DISPLAY_WORDS: &str = "quick terminal display screen monitor mouse pointer cursor active window menu bar primary";
pub(super) const EDGE_WORDS: &str = "quick terminal pin edge top bottom left right side attach dock centre center floating";
pub(super) const WIDTH_WORDS: &str = "quick terminal width wide size percent share screen";
pub(super) const HEIGHT_WORDS: &str = "quick terminal height tall size percent share screen";
pub(super) const BLUR_WORDS: &str = "quick terminal hide focus blur click away elsewhere lost leave other window";
pub(super) const SHARING_WORDS: &str = "quick terminal screen sharing recording screenshot private hidden capture video call meeting";

/// The titles of the rows, as the page says them. `mac_only::ABSENT` holds the same words.
pub(super) fn switch_title() -> &'static str {
    tr!("Quick terminal")
}

// The rows under the switch say what the panel does, without its name again: they stand right under the switch and its key, and the words of the search carry the name.
pub(super) fn display_title() -> &'static str {
    tr!("Opens on")
}

pub(super) fn edge_title() -> &'static str {
    tr!("Pinned to")
}

pub(super) fn width_title() -> &'static str {
    tr!("Width")
}

pub(super) fn height_title() -> &'static str {
    tr!("Height")
}

pub(super) fn blur_title() -> &'static str {
    tr!("Hide when unfocused")
}

pub(super) fn sharing_title() -> &'static str {
    tr!("Hide from sharing")
}

/// What stands under a title that does not say it all: a row whose title says it (the width, the height, when it hides) has no words under it.
pub(super) fn switch_about() -> &'static str {
    tr!("A terminal in a panel over every app, put away with its shell still running")
}

/// Under the key: what a second press does, once there is a key, and what is missing until there is one (the switch alone brings nothing).
pub(super) fn key_about(key_set: bool) -> &'static str {
    if key_set {
        tr!("Press it again to put the panel away")
    } else {
        tr!("Set a key to show the panel from any app")
    }
}

pub(super) fn display_about() -> &'static str {
    tr!("The screen it comes up on")
}

pub(super) fn edge_about() -> &'static str {
    tr!("The edge it sits against. Off leaves it floating in the middle")
}

pub(super) fn sharing_about() -> &'static str {
    tr!("Not in a shared screen, a recording or a screenshot")
}

/// A share as a stepper says it.
fn shown(percent: u32) -> String {
    format!("{percent}%")
}

/// The share one press down and one press up from `now`: none at the ends, and a share that the file says by hand (33) steps to the nearest bound.
pub(super) fn neighbours(now: u32) -> (Option<u32>, Option<u32>) {
    let (least, most) = (quick_terminal::SHARE_LEAST, quick_terminal::SHARE_MOST);
    ((now > least).then(|| now.saturating_sub(STEP).max(least)), (now < most).then(|| (now + STEP).min(most)))
}

impl SettingsView {
    /// The switch of the panel: a row of the keys that work from any app.
    pub(super) fn quick_terminal_switch(&self, cx: &mut Context<Self>) -> Item {
        self.row(switch_title(), switch_about(), SWITCH_WORDS, self.switch("quick-terminal", self.config.quick_terminal.enabled, Pick::QuickTerminal, cx))
    }

    /// The rows under the switch, drawn only while it is on (`calm::dependents`): one for each thing the panel can be told. They stand in a fold of their own, which opens when the switch is turned on.
    pub(super) fn quick_terminal_rest(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let settings = &self.config.quick_terminal;
        calm::dependents(settings.enabled, || self.quick_terminal_rows(cx))
    }

    fn quick_terminal_rows(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let settings = &self.config.quick_terminal;
        let mut items = Vec::new();
        items.push(self.row_told(
            shortcut_name(Shortcut::QuickTerminal),
            self.shortcut_detail(Shortcut::QuickTerminal, key_about(!settings.key.trim().is_empty())),
            KEY_WORDS,
            self.shortcut(Shortcut::QuickTerminal, cx),
        ));
        let display = self.segments(
            "quick-terminal-display",
            &[(tr!("Mouse"), QuickDisplay::Mouse), (tr!("Active window"), QuickDisplay::Window), (tr!("Menu bar"), QuickDisplay::MenuBar)],
            settings.display,
            Pick::QuickDisplay,
            cx,
        );
        items.push(self.row(display_title(), display_about(), DISPLAY_WORDS, display));
        let edge = self.segments(
            "quick-terminal-edge",
            &[
                (tr!("Off"), QuickEdge::Off),
                (tr!("Top"), QuickEdge::Top),
                (tr!("Left"), QuickEdge::Left),
                (tr!("Right"), QuickEdge::Right),
                (tr!("Bottom"), QuickEdge::Bottom),
            ],
            settings.edge,
            Pick::QuickEdge,
            cx,
        );
        items.push(self.row(edge_title(), edge_about(), EDGE_WORDS, edge));
        let (across, down) = quick_terminal::shares(settings.edge, settings.width, settings.height);
        let (least, most) = (f64::from(quick_terminal::SHARE_LEAST), f64::from(quick_terminal::SHARE_MOST));
        let (width_down, width_up) = neighbours(across);
        let width = self.stepper_walk(
            "quick-terminal-width",
            shown(across),
            Some(Pick::QuickWidth(across)),
            width_down.map(Pick::QuickWidth),
            width_up.map(Pick::QuickWidth),
            Some(number_drag::Walk::new(f64::from(across), number_drag::Step::whole(f64::from(STEP)), (least, most), |percent| Pick::QuickWidth(percent as u32))),
            cx,
        );
        items.push(self.row(width_title(), "", WIDTH_WORDS, width));
        let (height_down, height_up) = neighbours(down);
        let height = self.stepper_walk(
            "quick-terminal-height",
            shown(down),
            Some(Pick::QuickHeight(down)),
            height_down.map(Pick::QuickHeight),
            height_up.map(Pick::QuickHeight),
            Some(number_drag::Walk::new(f64::from(down), number_drag::Step::whole(f64::from(STEP)), (least, most), |percent| Pick::QuickHeight(percent as u32))),
            cx,
        );
        items.push(self.row(height_title(), "", HEIGHT_WORDS, height));
        items.push(self.row(blur_title(), "", BLUR_WORDS, self.switch("quick-terminal-hide-on-blur", settings.hide_on_blur, Pick::QuickHideOnBlur, cx)));
        items.push(self.row(
            sharing_title(),
            sharing_about(),
            SHARING_WORDS,
            self.switch("quick-terminal-hide-during-sharing", settings.hide_during_sharing, Pick::QuickHideDuringSharing, cx),
        ));
        items
    }

    /// The row of the switch that the search reads.
    pub(super) fn quick_terminal_switch_searchable(&self) -> (&'static str, String, &'static str, Option<&'static str>) {
        (switch_title(), switch_about().to_string(), SWITCH_WORDS, None)
    }

    /// The rows under the switch that the search reads, in the order of `quick_terminal_rest`: they are in the fold of the panel.
    pub(super) fn quick_terminal_rest_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let fold = Some(super::keyboard_page::QUICK_ID);
        if !self.config.quick_terminal.enabled {
            return Vec::new();
        }
        let key_line = self
            .shortcut_detail(Shortcut::QuickTerminal, key_about(!self.config.quick_terminal.key.trim().is_empty()))
            .map(|(text, _)| text.to_string())
            .unwrap_or_default();
        vec![
            (shortcut_name(Shortcut::QuickTerminal), key_line, KEY_WORDS, fold),
            (display_title(), display_about().to_string(), DISPLAY_WORDS, fold),
            (edge_title(), edge_about().to_string(), EDGE_WORDS, fold),
            (width_title(), String::new(), WIDTH_WORDS, fold),
            (height_title(), String::new(), HEIGHT_WORDS, fold),
            (blur_title(), String::new(), BLUR_WORDS, fold),
            (sharing_title(), sharing_about().to_string(), SHARING_WORDS, fold),
        ]
    }

    /// The line a script reads for this part: none while the panel is off, so that the page says what it said, and none on a page drawn as Windows draws it, which has no row to tell of.
    pub(super) fn quick_terminal_describe(&self) -> String {
        let settings = &self.config.quick_terminal;
        if !settings.enabled || mac_only::hides_rows() {
            return String::new();
        }
        let (across, down) = quick_terminal::shares(settings.edge, settings.width, settings.height);
        format!(
            "  quick terminal: key {}, opens on {}, pinned to {}, {across}% by {down}%, hide when focus is lost {}, out of screen sharing {}\n",
            describe_key(!settings.key.trim().is_empty(), &settings.key),
            settings.display.word(),
            settings.edge.word(),
            settings.hide_on_blur,
            settings.hide_during_sharing,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_has_a_step_on_each_side_of_it_and_none_beyond_the_ends() {
        assert_eq!(neighbours(50), (Some(45), Some(55)));
        assert_eq!(neighbours(20), (None, Some(25)), "nothing is below the least share");
        assert_eq!(neighbours(100), (Some(95), None), "nothing is above the whole screen");
        assert_eq!(neighbours(22), (Some(20), Some(27)), "a share that the file says by hand steps down to the least and not past it");
        assert_eq!(neighbours(98), (Some(93), Some(100)), "and up to the whole and not past it");
    }

    #[test]
    fn the_rows_are_named_as_the_list_of_the_rows_that_windows_has_not_names_them() {
        for title in [
            switch_title(),
            shortcut_name(Shortcut::QuickTerminal),
            display_title(),
            edge_title(),
            width_title(),
            height_title(),
            blur_title(),
            sharing_title(),
        ] {
            assert!(mac_only::absent_on(true, Page::Shortcuts, title), "{title} is hidden on a Windows page");
            assert!(!mac_only::absent_on(false, Page::Shortcuts, title), "{title} is drawn on a Mac");
        }
    }
}
