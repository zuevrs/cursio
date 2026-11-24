//! The card of one pane (b3332, Rex Beta's hover card for a single pane): what a tab says of itself when it is rested on (its mark, how it stands, its folder, what its agent
//! said last, what runs in it), for one pane of the tab, opened when the pointer rests on the pane's head. A tab of one pane has that card from its chip and its row already;
//! a tab of two panes or more has the list of its panes for a card, and this is where one pane of them tells what it alone has.

use super::*;

impl Workspace {
    /// The card of the pane `pane`, for what shows when its head is rested on, or none when the pane has nothing to say of itself. The card is the tab's (`facts_card_of`), made for
    /// this pane: its name, its folder, its branch, what its agent said last, its programs, with the rows of its neighbours left out.
    pub(super) fn pane_card(&self, pane: PaneId, cx: &Context<Self>) -> Option<impl Fn(&mut Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static + use<>> {
        let ix = self.tab_of_pane(pane)?;
        let name = self.pane_name(pane, cx);
        let folder = self.panes.get(&pane)?.terminal.read(cx).folder().filter(|folder| *folder != name);
        self.facts_card_of(ix, Some(pane), name, folder, cx)
    }
}
