//! How far Cursio looks after its own updates, as ONE choice: the list of `Set update automation...` in the palette (his b4163) and the row `Update automatically` of Settings, Updates (his b6167)
//! are made from the same steps. The keys `check_updates`, `download_updates` and `install_updates` make a ladder: `check_updates` is the first step, `download_updates` is the look's own, and
//! `install_updates` goes on from the download (and is for a build that can bring a new version in beside itself: a PC that runs from the folders of its setup, a Mac that runs from an app it can replace).
//! A pick of a step writes what the three keys say for it (`Pick::UpdateAutomation`): nothing here is a setting of its own.

use super::setting_lists::Value;
use super::*;

/// A step of the ladder, from the least to the most that Cursio does by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Level {
    /// Nothing: the look is off (and so is the download, which is the look's own).
    Off,
    /// The look is on and the download is off: a newer version is told, and left there for the person to fetch.
    Look,
    /// The look and the download are on, and the install is off: the file is fetched and checked, and the person presses to go on.
    Download,
    /// All three are on: the file that is whole is opened beside the build that runs, and started where the window cannot be seen.
    Install,
}

impl Level {
    /// The steps that this build offers, in order: the last only where the build can install by itself (`can_install`).
    pub(crate) fn all(can_install: bool) -> Vec<Level> {
        let mut steps = vec![Level::Off, Level::Look, Level::Download];
        if can_install {
            steps.push(Level::Install);
        }
        steps
    }

    /// Where the settings stand on the ladder. The download and the install are the look's own, so a file that has the look off is at `Off` whatever it says of them; an install that
    /// no download feeds, or that this build cannot do, is no step.
    pub(crate) fn of(config: &Config, can_install: bool) -> Level {
        if !config.check_updates() {
            Level::Off
        } else if !config.download_updates() {
            Level::Look
        } else if can_install && config.install_updates {
            Level::Install
        } else {
            Level::Download
        }
    }

    /// What a pick of the step writes. `Off` turns the look off and leaves the file's words for the other two, as the page does while its look is off; the other steps say all they stand for, and a
    /// build that has no row for the install leaves its key alone.
    pub(crate) fn pick(self, can_install: bool) -> Pick {
        match self {
            Level::Off => Pick::UpdateAutomation { check: false, download: None, install: None },
            Level::Look => Pick::UpdateAutomation { check: true, download: Some(false), install: can_install.then_some(false) },
            Level::Download => Pick::UpdateAutomation { check: true, download: Some(true), install: can_install.then_some(false) },
            Level::Install => Pick::UpdateAutomation { check: true, download: Some(true), install: Some(true) },
        }
    }

    /// The word of the step on the chip of the row `Update automatically` and in the list under it. A chip is 160 points at the most, and `Install updates automatically`, which the palette says,
    /// is cut there; the title of the row has the `automatically`.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Level::Off => tr!("Off"),
            Level::Look => tr!("Look for updates"),
            Level::Download => tr!("Download updates"),
            Level::Install => tr!("Install updates"),
        }
    }

    /// What the palette says (the word of the switch of Settings that the step was made of) and the words that find it besides.
    fn words(self) -> (String, &'static str) {
        match self {
            Level::Off => (tr!("Off").to_string(), tr_const!("off never none manual stop disable")),
            Level::Look => (tr!("Look for updates").to_string(), tr_const!("look check tell notify only manual")),
            Level::Download => (tr!("Download updates").to_string(), tr_const!("download fetch background ready")),
            Level::Install => (tr!("Install updates automatically").to_string(), tr_const!("install restart relaunch itself hands free")),
        }
    }
}

/// Whether this build can bring a new version in beside itself and start it, as the page of Settings offers its last step for it: a PC's (`windows_keys` is yes on Windows, and a test's own pretence of one), or a Mac's
/// whose app can be replaced from where it stands (`mac_install::here`).
pub(super) fn can_install() -> bool {
    crate::keymap::windows::windows_keys() || crate::mac_install::here().app().is_some()
}

/// The steps of the list that `Set update automation...` opens, as the settings are now.
pub(super) fn values(config: &Config) -> Vec<Value> {
    let can = can_install();
    let now = Level::of(config, can);
    Level::all(can)
        .into_iter()
        .map(|level| {
            let (label, words) = level.words();
            Value { label, pick: level.pick(can), on: level == now, words }
        })
        .collect()
}
