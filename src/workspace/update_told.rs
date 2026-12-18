//! What the window tells the Updates page of Settings about the update that it brings in beside itself, and what a press on that page asks of it. The card of the window says how far the update has got
//! (`Phase`: downloading, opening, checking, ready, starting, stopped) and has the buttons for it; the page is in another window, so it is TOLD the same standing in plain words (`Told`, whenever it
//! changes: `Shell::tell_the_update`), and its row of Cursio carries `Restart` and `Later` where the new build is in place, so that a person never has to find the card. A press on the page is only heard
//! (`Act`): the window does what the buttons of the card do (`update_from_settings`), so the one place that knows how an update goes stays the window's.

use super::update_window::Phase;
use super::*;
use crate::win_install::says::Language;

/// What the card says in place of its sentence while a program of the quick terminal would end with the restart and the person has not said yes, and what the page says under the row of Cursio then (without
/// its full stop): why the restart waits for the person's word. The button says what the next press does (`Restart anyway`).
pub(crate) const HELD_WORDS: &str = tr_const!("The quick terminal is running a program that the restart would end.");

/// How far the update that this window brings in beside itself has got, in a person's words and without the machinery of `Phase`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    /// The file is on its way, or its sum is being looked at again.
    Downloading,
    /// The file is opened beside the build that runs, and the new program is asked who it is.
    Installing,
    /// The new build is in place and the panes that run can stay: `Restart` opens it.
    Ready,
    /// The new build is in place but speaks another language than the panes that run: `Restart` brings the card back, which asks before it ends them.
    Asks,
    /// The new build is being started.
    Starting,
    /// It stopped, and why (the words have no full stop).
    Stopped(String),
}

impl Stage {
    /// The stage that a phase of the card is.
    pub(super) fn of(phase: &Phase) -> Stage {
        match phase {
            Phase::File => Stage::Downloading,
            Phase::Open | Phase::Check => Stage::Installing,
            Phase::Ready(Language::Same) => Stage::Ready,
            Phase::Ready(Language::Another { .. }) => Stage::Asks,
            Phase::Leaving => Stage::Starting,
            Phase::Failed(words) => Stage::Stopped(words.clone()),
        }
    }
}

/// What the page is told, whenever it changes: the stage of the update from the window, with the version it is of, and whether the window still starts the new build by itself (`Later` holds that back).
/// A window that has begun no update tells none, and a page that was told nothing draws its row of Cursio as it always did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Told {
    /// The version that the update is of, and how far it has got; none while nothing was begun.
    pub(crate) stage: Option<(String, Stage)>,
    /// Whether the new build is started by itself at a quiet moment (`Workspace::update_goes_by_itself`): the one case where `Later` has something to hold back.
    pub(crate) by_itself: bool,
    /// Whether the card has asked about a program of the quick terminal that the restart would end (`HELD_WORDS`) and waits for the person's yes: the row says why, and its button says what the next press does.
    pub(crate) held: bool,
}

/// What the page asks the window to do, as the buttons of its row of Cursio say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    /// `Retry` after a stop: the update begins again, as the card's `Update` does.
    Update,
    /// `Restart`: the new build is started, as the card's `Restart to update` does (where the panes would end the card comes back and asks).
    Restart,
    /// `Later`: the card goes, and the start that the window would make by itself waits for the next launch.
    Later,
    /// `Retry` after a download that failed: the file is asked for again now, whatever the pause after a failure says, and nothing is opened or put in place.
    Download,
}

impl Workspace {
    /// What the Updates page of Settings is told of the update from this window.
    pub(crate) fn update_told(&self) -> Told {
        let stage = self.update.inside.as_ref().map(|inside| (inside.version.clone(), Stage::of(&inside.phase)));
        // The page has the words for a program of the quick terminal only; where more would end the card says what, and the page's button brings it back (`update_inside_press`).
        let held = self.update.inside.as_ref().is_some_and(|inside| {
            inside.asked.is_some() && matches!(inside.phase, Phase::Ready(Language::Same)) && inside.shown.as_ref().is_none_or(crate::restart_impact::Impact::only_quick_terminal)
        });
        Told { stage, by_itself: self.update_goes_by_itself(), held }
    }

    /// A press on the row of Cursio on the Updates page: what the buttons of the card do. `Later` holds the start by itself back whether the card is up or not (the page has the button where the new
    /// build is in place, and the card may have been put away long since), which `update_later` does only for a card that speaks of this update.
    pub(crate) fn update_from_settings(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            Act::Update | Act::Restart => self.update_inside_press(window, cx),
            Act::Later => {
                self.update.later = true;
                self.update_card_done();
                cx.notify();
            }
            Act::Download => self.update_download_again(cx),
        }
    }
}
