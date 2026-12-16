//! The sign of a tab that is at work (b3316, his A1065a). The tile of the tab used to breathe (t5, `build65_tabs_park_splits_dnd`; Tern's tnFaceLive: the plate and its picture faded
//! from clear to a fifth and back over 2.4 s, each tab 200 ms behind the one before it, so that a wave went along the row); Rex Beta does not, it draws three small dots that light
//! one after the other, and the person was asked which of the two they wanted. Now the plate stands as it is and the work of a tab is told by ONE sign at the corner of its front
//! card: `work_motion::mark`, or, where a program of the tab says how far it has got, the pie of that number (`progress_bar::pie`, b3330). A tab whose Thread is the one in front with
//! its live line up tells its work by that line, and the sign stands still in the same box (`work_motion::moves_for`); so it does where motion is not wanted.

use super::*;
use crate::mark::Status;
use crate::progress::Shown;
use crate::progress_bar::pie;
use crate::work_motion::{self, Beat, Place, Size};

/// What stands at the corner of a tab's card while its agent is at work: the pie of the number that a program of the tab says, where one does (b3330), else the sign of the work
/// (`work_motion::mark` for a tab, of the size that the corner of its card has: `sign`). A number is a fact and not a motion, so the pie is drawn for the tab in front and where motion is not wanted too.
fn at_work(sign: Size, in_front: bool, shown: Option<Shown>, theme: Theme, id: gpui_kit::ElementId) -> gpui_kit::AnyElement {
    match shown.filter(|shown| pie::fraction(*shown).is_some()) {
        Some(shown) => div().flex_none().child(pie::view(shown, &theme, &id.to_string(), sign.across())).into_any_element(),
        None => work_motion::mark(Place::Tab, sign, in_front, theme.working(), Beat::Own(id)),
    }
}

/// The tile of the tab as it is drawn, for a card of `place` (`build147`: the front card of a stack is 24 x 20 and the one of a pile in the list is 20 x 20 with cards behind it):
/// `mark::tile_at` with what stands at its corner while the tab is at work (`at_work`). `colour` is whether the icon shows its colour (`tab_icon_colour`: `mark::colour_shows`).
/// `in_front` is whether the Thread of the tab is the one in front with its live line up (`Workspace::line_up_in_front`, A829): then the sign stands still, because the one line of the
/// Thread tells the work. `shown` is how far a program of the tab says it has got, where one does: the pie of it takes the place of the sign at the corner (b3330). Only the list gives
/// one; the strip gives none, since it says the number with the ring on the card (b3328).
#[allow(clippy::too_many_arguments)]
pub(super) fn tile_at(
    place: widgets::Place,
    tint: impl Into<widgets::Tint>,
    face: widgets::Face,
    status: Option<Status>,
    theme: Theme,
    id: impl Into<gpui_kit::ElementId>,
    colour: bool,
    in_front: bool,
    shown: Option<Shown>,
) -> gpui_kit::Div {
    // The grid's Mark column: a state whose mark is turned off has no dot on the tile, and with `tab_status` off no tab has one (`notify::marks`).
    let status = crate::notify::marks::keep_on_tab(status);
    let id = id.into();
    mark::tile_at(place, tint, face, status, theme, colour, move |sign| at_work(sign, in_front, shown, theme, id))
}

/// `tile_at` for the card of the pane that has the keyboard in the tab that is in front (the list's fan): the same card with the plate in the colour of the text and the picture in
/// the colour of the ground it stands on, so that the one pane the keyboard is in is the card that reads first, whatever the agent's own colour is. How the pane stands stays at the
/// card's corner as it does on any card.
#[allow(clippy::too_many_arguments)]
pub(super) fn tile_contrast_at(
    place: widgets::Place,
    tint: impl Into<widgets::Tint>,
    face: widgets::Face,
    status: Option<Status>,
    theme: Theme,
    id: impl Into<gpui_kit::ElementId>,
    colour: bool,
    in_front: bool,
    shown: Option<Shown>,
) -> gpui_kit::Div {
    let status = crate::notify::marks::keep_on_tab(status);
    let id = id.into();
    let solid = |ink: gpui_kit::Hsla| gpui_kit::Hsla { a: 1.0, ..ink };
    let paint = widgets::card_painted(place, tint.into(), &face, colour, theme);
    let paint = widgets::Painted { plate: solid(theme.text), shaded: false, on: solid(theme.ground), bands: None, ..paint };
    mark::tile_painted_at(place, paint, face, status, theme, move |sign| at_work(sign, in_front, shown, theme, id))
}

impl Workspace {
    /// Whether the icon of the pane that is (`front_pane`) or is not the one with the keyboard in the tab at `ix` shows its colour: the rule
    /// of `tab_icon_colour` (`mark::colour_shows`), asked for the strip, the list of tabs and the overview alike.
    pub(super) fn tab_in_colour(&self, ix: usize, front_pane: bool) -> bool {
        mark::colour_shows(self.config.tab_icon_colour, ix == self.active, front_pane)
    }

    /// How far the programs of a tab say they have got (`OSC 9;4`): what the first of them that says a number shows, the pane that speaks for the tab (`lead`) first, then the others.
    /// None where no program of it says a number: a program that goes round and cannot say how far has the sign of the work, not a pie.
    pub(super) fn tab_progress(&self, leaves: &[PaneId], lead: Option<PaneId>, cx: &gpui_kit::App) -> Option<Shown> {
        lead.into_iter()
            .chain(leaves.iter().copied())
            .find_map(|id| self.panes.get(&id)?.terminal.read(cx).progress().map(|(shown, _)| shown).filter(|shown| shown.number().is_some()))
    }

    /// How far the programs of the tab at `ix` say they have got, for the head of its card (`tab_facts`): the card is a view of its own and asks the window each time it is drawn.
    pub(super) fn card_progress(&self, ix: usize, cx: &gpui_kit::App) -> Option<Shown> {
        let tab = self.tabs.get(ix)?;
        self.tab_progress(&self.float.panes(tab), Some(self.naming_pane(tab)), cx)
    }

    /// Whether the Thread in `pane` has its live line up (`chat_ui::line_stands`): at work, ready, not asking, not waiting to try again, its computer
    /// there. Where it has, the line is what tells the work of that pane, and the marks that stand before the person for the same work stand still
    /// (`work_motion`, A829). A pane that is no Thread, or whose Thread is not what it shows (the agent's own screen is), has no line.
    pub(super) fn pane_line_up(&self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&pane).is_some_and(|view| {
            let terminal = view.terminal.read(cx);
            view.shows_chat() && terminal.chat().is_some_and(|log| crate::chat_ui::line_stands(log, terminal.link_is_said()))
        })
    }

    /// Whether the work of the tab at `ix` is told by a live line in front of the person: the tab is the one in front, and every pane of it that is at work is a
    /// Thread whose line is up. A pane that works with no line (an agent in its own screen, a Thread that waits to try again) keeps the mark of its tab turning,
    /// since nothing else says that it works, and so does every tab behind.
    pub(super) fn line_up_in_front(&self, ix: usize, cx: &gpui_kit::App) -> bool {
        ix == self.active
            && self.tabs.get(ix).is_some_and(|tab| self.float.panes(tab).iter().all(|pane| self.pane_line_up(*pane, cx) || !self.pane_at_work(*pane, cx)))
    }

    /// Whether anything says that the agent in `pane` is at work: the log of its Thread, or the word of an agent in its own screen.
    fn pane_at_work(&self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&pane).is_some_and(|view| {
            let terminal = view.terminal.read(cx);
            terminal.chat().is_some_and(|log| log.working.is_some())
                || terminal.status.as_ref().is_some_and(|status| status.state == AgentState::Working)
        })
    }
}
