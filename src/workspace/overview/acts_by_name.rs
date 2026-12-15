//! `Fix CI`, `Merge` and `Bring back` by name: three rows of the palette for what a card of the Board has a button for. A person at the keyboard had a word of the palette for every other button of a card
//! and none for these three (`acts_reach_tests`). Each row presses the very button, through the same function and so with the same ask: `Fix CI` and `Merge` go through `Workspace::board_do`, as the click on
//! the card's button does (the checks that failed are read away from the window and put on the agent's line for the person to look over and send; `Merge` opens the one sheet that asks before GitHub is asked
//! to merge), and `Bring back` through `Workspace::board_bring_back`, as the click on a helper's row does (one launch under the Manager, whose caps and power rule the server says, and whose refusal stands
//! on the row).
//!
//! A row is listed for the card that the keys of the Board are on, when it has the button, which is asked of the very things that draw the button (`board_glance`: the column of the card in the layout, how its
//! tab stands, what the Board has read of its pull request). That card is the one in front when the Board opens, or the one that the person moved to with the arrows or the pointer. What a card offers is
//! read from the pull requests that the Board keeps up to date only while it is open (`board_reads`), so a search that was opened with the Board shut lists none of the three: a button that is not drawn is not offered.
//!
//! The search puts the Board away as it opens (`overview_left`), so the card is asked at that moment and kept for as long as the search is (`Goto::board`): the rows stay in its list when it is made again, and
//! a pick presses the button for that card, bringing the Board back on it where the answer of the button is said on the card (`Fix CI`, `Bring back`). `Merge` opens its sheet over the tab, as the button does.
//!
//! `Bring back` has one button for each helper that is over, in the block under the last card of the family. The row presses the newest of them that has a way back and is not waiting for the server
//! already (the first button that a press would be answered by), and says in its second line which helper that is. Pressed again, it brings back the next. A press that finds nothing to do (a key
//! that was given to a row, with the Board shut or on another card) says why on the card, or in the pane in front when the Board is shut, and asks nothing.

use super::board::{Act, Offer};
use super::*;
use crate::palette::Command;
use crate::reasons::{Reason, Spot};

/// What the card that the keys of the Board are on offers by name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Doors {
    /// The tab of the card that the keys are on, by its number (the tabs may move while a search is open over the Board): the tab that the buttons are pressed for.
    tab: u64,
    /// The card has the button `Fix CI`.
    fix_ci: bool,
    /// The card has the button `Merge`.
    merge: bool,
    /// The helper that `Bring back` starts: the Manager's pane, the helper's entry, and the words that tell it apart from the others that are over.
    back: Option<(PaneId, u64, String)>,
}

impl Doors {
    /// What the buttons of one card offer (`offer`), and the helper that is over in its family, if one can be asked for: the rows are listed by these.
    fn of(tab: u64, offer: Offer, back: Option<(PaneId, u64, String)>) -> Doors {
        let has = |act: Act| offer.acts().any(|offered| offered == act);
        Doors { tab, fix_ci: has(Act::FixCi), merge: has(Act::Merge), back }
    }

    /// Whether the row of `command` is listed: a row of these three where its button is, and any other row, which is not this question's to ask, as it was.
    pub(in crate::workspace) fn lists(&self, command: Command) -> bool {
        match command {
            Command::BoardFixCi => self.fix_ci,
            Command::BoardMerge => self.merge,
            Command::BoardBringBack => self.back.is_some(),
            _ => true,
        }
    }

    /// The words of the helper that `Bring back` would start, for the second line of its row.
    pub(in crate::workspace) fn helper(&self) -> Option<&str> {
        self.back.as_ref().map(|(_, _, said)| said.as_str())
    }
}

impl Workspace {
    /// What the card that the keys of the Board are on offers by name, read now. None while the Board is shut, and for a keyed card that the Board does not draw (a tab of plain shells has no card).
    pub(in crate::workspace) fn board_doors(&self, cx: &gpui_kit::App) -> Option<Doors> {
        let overview = self.overview.as_ref()?;
        let ix = overview.cursor;
        let tab = self.tabs.get(ix)?.id;
        let agents = self.agents(cx);
        let laid = self.board_layout(&agents, cx);
        if !laid.shows(ix) {
            return None;
        }
        // The buttons of the card as it is drawn: the column that the layout gave it, how its tab stands, and what the Board has read of it.
        let glance = self.board_glance(ix, laid.own[ix], &self.card_stand(ix, &agents), &agents, overview, cx);
        let back = self.closed_block_of_family(ix, &laid).and_then(|block| block.to_bring_back());
        Some(Doors::of(tab, glance.offer, back))
    }

    /// What the rows of the palette are listed by: the card of the Board as it is now, and while a search is open, the card that the Board's keys were on when it was opened over the Board, which the
    /// search put away (`Goto::board`).
    pub(in crate::workspace) fn board_doors_for_search(&self, cx: &gpui_kit::App) -> Option<Doors> {
        self.board_doors(cx).or_else(|| self.palette.is_some().then(|| self.goto.board.clone()).flatten())
    }

    /// The Board, open on the card of the tab at `ix`: where a search put it away, `Fix CI` and `Bring back` say their answers on the card and on its row, and those are drawn by the Board.
    fn board_back_on(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.overview.is_none() {
            self.open_overview(window, cx);
        }
        if let Some(overview) = self.overview.as_mut() {
            overview.cursor = ix;
        }
    }

    /// The press of `Fix CI`, `Merge` or `Bring back` of the palette: the button's own press, for the card that the keys of the Board are on, as the card offers it now, or offered it when the search that
    /// it was picked in was opened over the Board. Where no card offers it (a key that was given to the row, a press with the Board shut, or after the card went) the card says why, or the pane in front
    /// when the Board is shut, and nothing is asked.
    pub(in crate::workspace) fn board_act_by_name(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        let kept = self.goto.board.take();
        let doors = self.board_doors(cx).or(kept).filter(|doors| doors.lists(command));
        let at = doors.as_ref().and_then(|doors| self.tabs.iter().position(|tab| tab.id == doors.tab));
        let (Some(doors), Some(ix)) = (doors, at) else {
            let words = Reason::NoBoardCardForThis.at(Spot::Notice).to_string();
            match self.overview.as_ref().and_then(|overview| self.tabs.get(overview.cursor)).map(|tab| tab.id) {
                Some(tab) => self.board_say(tab, words, cx),
                None => self.say_plain_here(words, cx),
            }
            return;
        };
        match command {
            // `Fix CI` and `Bring back` leave the Board open, with the answer to come on the card: the search took the keyboard to the pane in front, and the keys of the Board go back into it.
            Command::BoardFixCi => {
                self.board_back_on(ix, window, cx);
                self.board_do(Act::FixCi, ix, window, cx);
                self.focus_overview(window, cx);
            }
            Command::BoardBringBack => {
                self.board_back_on(ix, window, cx);
                if let Some((manager, id, _)) = doors.back {
                    self.board_bring_back(manager, id, cx);
                }
                self.focus_overview(window, cx);
            }
            // The tab of the card comes to the front, the Board goes and the sheet opens over it: the keyboard is the sheet's.
            Command::BoardMerge => self.board_do(Act::Merge, ix, window, cx),
            _ => {}
        }
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "acts_by_name_tests.rs"]
mod tests;
