//! The row `Interface style`: Glass or Classic, as the two words of one track under the miniature of the window (`miniature.rs`), which draws the window in the style that is really worn. Where the
//! computer cannot be what is asked (the system asks for less transparency, or this build cannot see through a window at all) the miniature is drawn Classic, and the line under it says why in
//! the words of the system (`plan`), so that the choice is never one that does nothing without a word.

use super::mac_only::windows_here;
use super::*;
use crate::backdrop::Backdrop;
use crate::config::InterfaceStyle;
use crate::theme::{Theme, glass_supported};

#[cfg(test)]
mod classic_ground_tests;

/// What the row says under its title: what each of the two words is.
pub(super) const ABOUT: &str = tr_const!("Glass lets the desktop show through; Classic is solid");

/// The words under the miniature where the style that is asked for cannot be worn: what each style is, and why Glass is not what it says. A Mac's say what its System Settings call the switch; Windows' name the three switches of Windows that make a window solid.
pub(super) const NOTE: &str = tr_const!("Glass lets the desktop show faintly through the window. Classic is solid.");
pub(super) const NOTE_REDUCED: &str = tr_const!("Reduce transparency is on in System Settings: Classic is used");
pub(super) const NOTE_UNSUPPORTED: &str = tr_const!("This computer cannot show the desktop through a window: Classic is used");
pub(super) const NOTE_WINDOWS: &str = tr_const!("Glass lets the desktop show faintly through the window. Classic does not.");
pub(super) const NOTE_REDUCED_WINDOWS: &str = tr_const!("Windows is set to show no transparency (Transparency effects, Battery saver or high contrast): Classic is used");
pub(super) const NOTE_UNSUPPORTED_WINDOWS: &str = tr_const!("This version of Windows cannot show the desktop through a window: Classic is used");

/// What the row shows on this computer and with this setting of the system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Plan {
    /// Whether Glass is a choice at all: not where the computer cannot show the desktop through a window.
    pub(super) glass_choice: bool,
    /// Whether the system overrides the choice: Reduce transparency is on, so Classic is used whatever is chosen.
    pub(super) overridden: bool,
    /// The one line about the style, which the page draws under the miniature where the style that is worn is not the one that is chosen.
    pub(super) note: &'static str,
}

/// What the row shows, from whether the build can show the desktop through a window, whether the system asks for less transparency, and whether the system is Windows (which says it in its own words).
pub(super) fn plan(supported: bool, reduce_transparency: bool, windows: bool) -> Plan {
    let (note, reduced, unsupported) = if windows { (tr!(NOTE_WINDOWS), tr!(NOTE_REDUCED_WINDOWS), tr!(NOTE_UNSUPPORTED_WINDOWS)) } else { (tr!(NOTE), tr!(NOTE_REDUCED), tr!(NOTE_UNSUPPORTED)) };
    match (supported, reduce_transparency) {
        (false, _) => Plan { glass_choice: false, overridden: false, note: unsupported },
        (true, true) => Plan { glass_choice: true, overridden: true, note: reduced },
        (true, false) => Plan { glass_choice: true, overridden: false, note },
    }
}

impl Plan {
    /// The line that goes under the miniature, only where the style that is worn is not the one that the person has: this computer has no Glass to ask for, or the system has asked for less
    /// transparency of a person who chose Glass.
    pub(super) fn caption(&self, asks_for_glass: bool) -> Option<&'static str> {
        if !self.glass_choice {
            return Some(self.note);
        }
        (self.overridden && asks_for_glass).then_some(self.note)
    }
}

/// The Classic look as the miniature shows it over `behind`: as the window wears it, by the one rule of whether a window sees through (`glass::dressed`). The window lays its own solid ground over
/// whatever the system draws behind it, Mica included, so the picture has the scheme's solid ground and its own words there; only a material that the environment forces, which the window then
/// shows through, is drawn behind it.
pub(super) fn classic_look(plain: Theme, behind: Backdrop) -> Theme {
    crate::glass::dressed(plain.on(behind), behind)
}

impl SettingsView {
    /// What the page says of the miniature and of the row, for tests and scripts: the style that is chosen, whether Glass is a choice here, the look the miniature wears and the one line under it.
    pub(super) fn describe_interface_style(&self) -> String {
        let plan = plan(glass_supported(), crate::access::reduce_transparency(), windows_here());
        let chosen = match self.config.interface_style {
            InterfaceStyle::Glass => "glass",
            InterfaceStyle::Classic => "classic",
        };
        let choices = match (plan.glass_choice, plan.overridden) {
            (false, _) => "classic only",
            (true, true) => "glass (not used), classic",
            (true, false) => "glass, classic",
        };
        let scene = miniature::Scene::of(&self.config, &self.theme, miniature::Facts::here());
        format!("  interface style: {chosen}; choices: {choices}; miniature: {}; note: {}\n", scene.said(), plan.note)
    }

    /// The row's control: the two words of a track, Glass and Classic. Where the computer cannot show the desktop through a window Glass is not one of them and the track is the one word that
    /// is left. The track keeps the names the two cards had (`style-card-glass`, `style-card-classic`).
    pub(super) fn interface_style_control(&self, cx: &mut Context<Self>) -> Div {
        let plan = plan(glass_supported(), crate::access::reduce_transparency(), windows_here());
        let chosen = self.config.interface_style;
        let glass = (tr!("Glass"), Pick::InterfaceStyle(InterfaceStyle::Glass));
        let classic = (tr!("Classic"), Pick::InterfaceStyle(InterfaceStyle::Classic));
        let group: Vec<_> = if plan.glass_choice { vec![glass, classic] } else { vec![classic] };
        let at = group.iter().position(|(_, pick)| *pick == Pick::InterfaceStyle(chosen)).or(Some(group.len() - 1));
        self.look_track("style-card", &group, at, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_offers_glass_where_the_desktop_can_show_through_and_only_classic_where_it_cannot() {
        assert_eq!(plan(true, false, false), Plan { glass_choice: true, overridden: false, note: NOTE });
        assert_eq!(plan(true, true, false), Plan { glass_choice: true, overridden: true, note: NOTE_REDUCED });
        for reduced in [false, true] {
            let plan = plan(false, reduced, false);
            assert!(!plan.glass_choice && !plan.overridden, "nothing to override where there is no Glass to choose");
            assert_eq!(plan.note, NOTE_UNSUPPORTED);
        }
        // The one line says what Reduce transparency does, in the words of System Settings.
        assert!(NOTE_REDUCED.starts_with("Reduce transparency is on in System Settings"), "{NOTE_REDUCED}");
        assert!(NOTE.contains("Glass") && NOTE.contains("Classic"), "{NOTE}");
    }

    #[test]
    fn on_windows_the_row_is_the_same_two_words_and_the_notes_name_the_switches_of_windows() {
        // Windows shows the desktop through a window from the version that blurs it (`backdrop::glass_here`), so the row has Glass there too.
        assert_eq!(plan(true, false, true), Plan { glass_choice: true, overridden: false, note: NOTE_WINDOWS });
        assert_eq!(plan(true, true, true), Plan { glass_choice: true, overridden: true, note: NOTE_REDUCED_WINDOWS });
        for reduced in [false, true] {
            let plan = plan(false, reduced, true);
            assert!(!plan.glass_choice && !plan.overridden, "nothing to override where there is no Glass to choose");
            assert_eq!(plan.note, NOTE_UNSUPPORTED_WINDOWS);
        }
        // The words are Windows' own: the three switches that make a window solid are named, and no word is a Mac's.
        for switch in ["Transparency effects", "Battery saver", "high contrast"] {
            assert!(NOTE_REDUCED_WINDOWS.contains(switch), "{NOTE_REDUCED_WINDOWS}");
        }
        for note in [NOTE_WINDOWS, NOTE_REDUCED_WINDOWS, NOTE_UNSUPPORTED_WINDOWS] {
            assert!(!note.contains("System Settings") && !note.contains("Mac") && !note.contains("Reduce transparency"), "{note}");
            assert!(!note.contains("machine") && !note.contains("copy"), "the window's vocabulary: {note}");
        }
    }

    #[test]
    fn a_line_goes_under_the_miniature_only_where_the_style_worn_is_not_the_one_the_person_has() {
        let fine = plan(true, false, false);
        assert_eq!(fine.caption(true), None, "Glass is asked for and worn: nothing to say");
        assert_eq!(fine.caption(false), None);
        let reduced = plan(true, true, false);
        assert_eq!(reduced.caption(true), Some(NOTE_REDUCED), "Glass is asked for and the system takes it away: the line says so");
        assert_eq!(reduced.caption(false), None, "Classic is asked for and Classic is worn: there is nothing to explain");
        let bare = plan(false, false, false);
        assert_eq!(bare.caption(true), Some(NOTE_UNSUPPORTED));
        assert_eq!(bare.caption(false), Some(NOTE_UNSUPPORTED), "a computer without Glass says so whichever is asked for, as it has no choice to make");
    }
}
