//! When the head of a pane is drawn (`pane_head`, Rex Beta's `paneHeaderVisibility`): `hover` is the head as it always was (clear until the pointer is on its pane, drawn at rest where its pane
//! asks the person for something), `always` draws every head whole at all times, and `hidden` draws a head only where its pane asks the person for something. The command `Reveal pane head`
//! brings the head of the pane that has the keyboard whole in any of the three, and a second press puts it back (Rex's command of the name). Which parts a head has, and which of them it
//! draws at rest, are `pane_view::AtRest`'s; this file says only whether the head is held whole, or is not drawn at all.

use super::pane_view::{Asks, AtRest};
use super::*;
use crate::config::PaneHeadShows;

impl Workspace {
    /// Whether the head of this pane is drawn whole whatever the pointer does: the setting is `always`, or a hand brought it with `Reveal pane head`. A head that is held open keeps its
    /// buttons drawn, and the buttons of the bar that lie over it (`head_held_open`), so this is what makes a head whole.
    pub(super) fn head_is_shown_whole(&self, id: PaneId) -> bool {
        self.config.pane_head == PaneHeadShows::Always || self.head_revealed.contains(&id)
    }

    /// Whether the head of this pane is not drawn at all, not even under the pointer: the setting is `hidden`, nothing holds the head open (a menu or a card of it, a hand that brought it
    /// back) and the pane asks the person for nothing (a helper of a Terminal Manager that asks is its roster asking: `helpers_ask`). `asks` is what the head's own drawing reads
    /// (`AtRest::of`); the pointer is taken out of it, for with `hidden` the pointer brings nothing. The head keeps its room: the strip is there and empty, so no pane moves when the setting is changed or a head is brought back.
    pub(super) fn head_is_hidden(&self, id: PaneId, asks: Asks, helpers_ask: bool) -> bool {
        if self.config.pane_head != PaneHeadShows::Hidden || self.head_held_open(id) {
            return false;
        }
        let asking = AtRest::of(Asks { open: false, ..asks });
        !(asking.who || asking.state || asking.asleep || asking.words || helpers_ask)
    }

    /// One target for the Thread header and its shortcut. Assistant threads
    /// use their own details, other threads use the project side panel.
    pub(super) fn toggle_thread_inspector(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.panes.get(&id).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone()) else { return };
        self.focus_pane(id, window, cx);
        if self.space_tie(id, cx).is_some() {
            if chat.read(cx).space_is_up() {
                self.space_leave(id, cx);
            } else {
                self.space_show(id, cx);
            }
        } else {
            self.toggle_files(window, cx);
        }
        cx.notify();
    }

    /// `Reveal pane head`: the head of the pane that has the keyboard is drawn whole until the command is run again. Heads of panes that are gone are let go of with it.
    pub(super) fn reveal_pane_head(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| self.float.lead(tab)) else { return };
        self.head_revealed.retain(|pane| self.panes.contains_key(pane));
        if !self.head_revealed.remove(&id) {
            self.head_revealed.insert(id);
        }
        cx.notify();
    }
}
