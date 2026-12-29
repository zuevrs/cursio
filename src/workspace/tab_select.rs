//! Choosing several tabs at once (`build96`, t3; the study's Q2, way A). Cmd-click on a tab adds it to the chosen ones or takes it away,
//! Shift-click chooses every tab from the one clicked last to this one, as the strip or the list shows them. The chosen tabs wear the fill of
//! the tab in front; the x of a chosen tab and Cmd-W close all of them, after the asks that one tab has (a running agent, a pin, a lock), put
//! once for the lot. Escape, or a click on a tab with no key held, lets them go. Nothing here is saved: a window that is opened again has none
//! chosen, and there is no setting for any of it.

use super::*;

/// The tabs that were chosen, and the one that the next Shift-click counts from.
#[derive(Default)]
pub(super) struct Chosen {
    /// The ids of the chosen tabs, in the order they were added. Never one alone: one tab chosen is the tab in front, which is no choice.
    ids: Vec<u64>,
    /// The tab that was clicked last: a range begins there (the tab in front, while none was clicked).
    anchor: Option<u64>,
}

impl Chosen {
    pub(super) fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub(super) fn has(&self, id: u64) -> bool {
        self.ids.contains(&id)
    }

    pub(super) fn ids(&self) -> &[u64] {
        &self.ids
    }

    pub(super) fn clear(&mut self) {
        self.ids.clear();
        self.anchor = None;
    }

    /// A Cmd-click on the tab `id`, while `front` is the tab in front: it is chosen, or let go of when it was. The first Cmd-click chooses the
    /// tab in front with the one clicked, as it wears the fill that the chosen wear and a close that left it out would be a surprise.
    pub(super) fn toggle(&mut self, id: u64, front: u64) {
        if self.ids.is_empty() {
            self.ids.push(front);
        }
        match self.ids.iter().position(|chosen| *chosen == id) {
            Some(at) => {
                self.ids.remove(at);
            }
            None => self.ids.push(id),
        }
        self.anchor = Some(id);
        self.settle();
    }

    /// A Shift-click on the tab `id`: the tabs of `order` (the tab ids as the strip or the list shows them, the ones folded away left out)
    /// from the anchor to this one are the chosen, and no others. The anchor stays, so that the next Shift-click turns about the same tab.
    pub(super) fn range(&mut self, id: u64, front: u64, order: &[u64]) {
        let from = self.anchor.filter(|anchor| order.contains(anchor)).unwrap_or(front);
        let place = |wanted: u64| order.iter().position(|tab| *tab == wanted);
        let (Some(a), Some(b)) = (place(from), place(id)) else {
            return;
        };
        let (low, high) = (a.min(b), a.max(b));
        self.ids = order[low..=high].to_vec();
        self.anchor = Some(from);
        self.settle();
    }

    /// The tabs that are gone are let go of; with one left there is no choice.
    pub(super) fn forget_gone(&mut self, alive: impl Fn(u64) -> bool) {
        self.ids.retain(|id| alive(*id));
        if self.anchor.is_some_and(|anchor| !alive(anchor)) {
            self.anchor = None;
        }
        self.settle();
    }

    fn settle(&mut self) {
        if self.ids.len() < 2 {
            self.clear();
        }
    }
}

/// What closing the chosen tabs asks, once for the lot, when `held` of the `total` are pinned or of a locked project and no agent in them is
/// busy: the same line as a lock's, with the word that says both (`project_lock::bulk_asks`).
pub(super) fn group_asks(held: usize, total: usize) -> Option<String> {
    match (held, total) {
        (0, _) => None,
        // The lines are only asked for two tabs or more (a choice of one is no choice: `settle`), so the form for one is told for the sake of the rule.
        (held, total) if held >= total => Some(tr_n!(total, "Close {n} pinned or locked tab? Do it again to confirm", "Close {n} pinned or locked tabs? Do it again to confirm")),
        (held, total) => Some(tr_n!(
            total,
            "Close {n} tab, {held} of them pinned or locked? Do it again to confirm",
            "Close {n} tabs, {held} of them pinned or locked? Do it again to confirm",
            held = held
        )),
    }
}

/// The key that the ask for a group is pressed under: the same group asks again as the answer, another group asks anew. It has its own bit
/// (59) beside those of a pane's ask (62), of the bulk closers (61, 60) and of the quit (63).
pub(super) fn group_confirm_key(ids: &[u64]) -> u64 {
    let folded = ids.iter().fold(0_u64, |hash, id| hash.rotate_left(7) ^ id) & ((1_u64 << 59) - 1);
    folded | (1_u64 << 59)
}

impl Workspace {
    /// Whether the tab with this id is one of the chosen tabs.
    pub(super) fn is_chosen(&self, id: u64) -> bool {
        self.chosen.has(id)
    }

    /// Whether the tab in front is one of the chosen tabs: Cmd-W and the close of the tab are for the lot then.
    pub(super) fn front_is_chosen(&self) -> bool {
        self.tabs.get(self.active).is_some_and(|tab| self.chosen.has(tab.id))
    }

    /// A Cmd-click (`range` false) or a Shift-click (`range` true) on the tab at `ix`: it joins the chosen tabs, or leaves them, and the tab in
    /// front stays in front. A range goes by the tabs as they are shown, the ones folded away left out.
    pub(super) fn choose_tab(&mut self, ix: usize, range: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(id), Some(front)) = (self.tabs.get(ix).map(|tab| tab.id), self.tabs.get(self.active).map(|tab| tab.id)) else {
            return;
        };
        if range {
            // The list has left out what it folded away already (and keeps what waits, which `tab_folded` would drop); the strip's tabs are filtered.
            let order: Vec<u64> = match self.listed_tabs(window, cx) {
                Some(listed) => listed,
                None => (0..self.tabs.len()).filter(|at| !self.tab_folded(*at)).collect(),
            }
            .into_iter()
            .filter_map(|at| self.tabs.get(at).map(|tab| tab.id))
            .collect();
            self.chosen.range(id, front, &order);
        } else {
            self.chosen.toggle(id, front);
        }
        cx.notify();
    }

    /// A click on the tab at `ix` with `keys` held: Cmd chooses it with others, Shift chooses a range, and with neither the choice is let go of
    /// and the tab is gone to (a double click renames it), as it always was.
    pub(super) fn click_tab(&mut self, ix: usize, keys: gpui_kit::Modifiers, double: bool, window: &mut Window, cx: &mut Context<Self>) {
        if crate::keymap::windows::secondary(&keys) {
            self.choose_tab(ix, false, window, cx);
        } else if keys.shift {
            self.choose_tab(ix, true, window, cx);
        } else {
            self.chosen.clear();
            // The row was clicked: the tab is seen, and what ended in it is no longer kept in the list of what goes on.
            self.idle_seen_tab(ix, cx);
            if double {
                self.start_rename(ix, window, cx);
            } else {
                self.select_tab_at(ix, window, cx);
                // A row names the Thread even when its tab was already in front.
                // Close only the overlay on the selected pane. The Room keeps its live draft.
                if ix == self.active && self.focused_room(cx).is_some() {
                    self.room_action(crate::chat_ui::assistant_room::Action::Close, window, cx);
                }
            }
        }
    }

    /// The x of the tab at `ix`: it closes that tab, or all the chosen tabs when it is one of them.
    pub(super) fn close_by_x(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.get(ix).is_some_and(|tab| self.chosen.has(tab.id)) {
            self.request_close_chosen(false, window, cx);
        } else {
            self.request_close_tab(ix, window, cx);
        }
    }

    /// Whether Escape has something of the window's own to put away before it is anyone else's: the tabs or the rows of the Sessions list that are chosen, the drawer of a hidden list or the
    /// strip of hidden tabs that was brought. The root says so in its key context (`root_context`), and the field of a Thread, which is asked for Escape before these hear the key, leaves it
    /// to them where the agent works: the press that meant "let go of these" does not stop it.
    pub(super) fn escape_is_the_windows(&self) -> bool {
        !self.chosen.is_empty() || self.rows_are_chosen() || self.drawer_has_the_escape() || self.strip_has_the_escape()
    }

    /// The key context of the window's root: `Workspace`, and `WINDOW_ESCAPE` in it while Escape is the window's first (`escape_is_the_windows`).
    pub(super) fn root_context(&self) -> gpui_kit::KeyContext {
        let mut context = gpui_kit::KeyContext::parse(stringify!(Workspace)).unwrap_or_default();
        if self.escape_is_the_windows() {
            context.add(crate::chat_ui::WINDOW_ESCAPE);
        }
        context
    }

    /// Escape lets the chosen tabs go, and the chosen rows of the Sessions list (`session_select`), and then the key is used up: the pane under it (an agent that Escape interrupts, vim) is not sent a
    /// key that only meant "let go of these", and the drawer of a hidden list stays for the next one. What stands over the window has the first Escape (`escape_has_a_layer`) and the choice the
    /// next. The rows of the card of the strip, with the keyboard in them, are the exception: their own key lets them go (`sessions_list_key`) and the card stays for that press, so that one
    /// Escape does not do both and the next is the one that shuts the card; the key goes on to the card then.
    pub(super) fn chosen_key(&mut self, event: &KeyDownEvent, window: &Window, cx: &mut Context<Self>) {
        if event.keystroke.key != "escape" {
            return;
        }
        let held = &event.keystroke.modifiers;
        let plain = !(held.control || held.alt || held.platform || held.shift || held.function);
        if plain && self.escape_has_a_layer(window, cx) {
            return;
        }
        let in_the_card = self.sessions_card_open() && self.sessions_list_has_keys(window, cx);
        let mut let_go = false;
        if !self.chosen.is_empty() {
            self.chosen.clear();
            let_go = true;
            cx.notify();
        }
        if !in_the_card {
            let_go |= self.rows_let_go(cx);
        }
        if let_go && plain && !in_the_card {
            cx.stop_propagation();
        }
    }

    /// The tabs that are not there any more (closed, parked, moved into another tab) are let go of.
    pub(super) fn forget_gone_chosen(&mut self) {
        if !self.chosen.is_empty() {
            let alive: Vec<u64> = self.tabs.iter().map(|tab| tab.id).collect();
            self.chosen.forget_gone(|id| alive.contains(&id));
        }
    }
}

/// What the cross of a tab says under its name: where what it closes goes. A tab with an agent in it leaves the agent's session behind, and the Sessions list shows it again as a past one, which a
/// cross that says only `Close tab` does not tell; a tab with none (a shell) leaves nothing to find again. `agents` is how many of its panes run an agent.
pub(super) fn cross_hint(agents: usize) -> Option<&'static str> {
    (agents > 0).then(|| tr!(crate::row_verbs::CLOSE_KEEPS))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(chosen: &Chosen) -> Vec<u64> {
        chosen.ids().to_vec()
    }

    #[test]
    fn the_cross_of_a_tab_says_where_a_session_goes_only_for_a_tab_that_has_an_agent() {
        assert!(cross_hint(0).is_none(), "a shell leaves no session behind");
        assert!(cross_hint(1).is_some(), "one agent leaves its session");
        assert!(cross_hint(3).is_some(), "so do three");
    }

    #[test]
    fn the_first_cmd_click_chooses_the_tab_in_front_with_the_one_clicked_and_a_second_one_lets_it_go() {
        let mut chosen = Chosen::default();
        chosen.toggle(7, 3);
        assert_eq!(ids(&chosen), [3, 7]);
        chosen.toggle(9, 3);
        assert_eq!(ids(&chosen), [3, 7, 9]);
        chosen.toggle(7, 3);
        assert_eq!(ids(&chosen), [3, 9]);
        chosen.toggle(9, 3);
        assert!(chosen.is_empty(), "one tab chosen is no choice");
    }

    #[test]
    fn a_range_goes_from_the_anchor_to_the_tab_clicked_whichever_way_and_turns_about_the_anchor() {
        let order = [10, 11, 12, 13, 14, 15];
        let mut chosen = Chosen::default();
        chosen.range(13, 11, &order);
        assert_eq!(ids(&chosen), [11, 12, 13], "from the tab in front, while none was clicked");
        chosen.range(10, 11, &order);
        assert_eq!(ids(&chosen), [10, 11], "the same anchor, the other way");
        chosen.toggle(14, 11);
        assert_eq!(ids(&chosen), [10, 11, 14], "a Cmd-click sets the anchor");
        chosen.range(15, 11, &order);
        assert_eq!(ids(&chosen), [14, 15]);
    }

    #[test]
    fn a_range_with_an_anchor_that_is_not_shown_begins_at_the_tab_in_front_and_one_with_a_tab_that_is_not_shown_does_nothing() {
        let mut chosen = Chosen::default();
        chosen.toggle(99, 11);
        // 99 is folded away: it is not in the order, so the range begins at the tab in front.
        chosen.range(13, 11, &[10, 11, 12, 13]);
        assert_eq!(ids(&chosen), [11, 12, 13]);
        let before = ids(&chosen);
        chosen.range(77, 11, &[10, 11, 12, 13]);
        assert_eq!(ids(&chosen), before, "a tab that is not shown is no end of a range");
    }

    #[test]
    fn two_hundred_tabs_are_a_range_like_any_other_and_the_tabs_that_go_leave_the_choice() {
        let order: Vec<u64> = (1..=200).collect();
        let mut chosen = Chosen::default();
        chosen.range(200, 1, &order);
        assert_eq!(chosen.ids().len(), 200);
        chosen.forget_gone(|id| id % 2 == 0);
        assert_eq!(chosen.ids().len(), 100);
        chosen.forget_gone(|id| id == 2);
        assert!(chosen.is_empty(), "with one left there is no choice, and no anchor either");
        assert!(chosen.anchor.is_none());
    }

    #[test]
    fn clearing_forgets_the_anchor() {
        let mut chosen = Chosen::default();
        chosen.toggle(5, 1);
        chosen.clear();
        assert!(chosen.is_empty() && chosen.anchor.is_none());
    }

    #[test]
    fn a_group_that_has_a_pin_or_a_lock_asks_once_in_the_words_of_the_lock_and_a_free_group_does_not_ask() {
        assert_eq!(group_asks(0, 4), None);
        assert_eq!(group_asks(1, 3).as_deref(), Some("Close 3 tabs, 1 of them pinned or locked? Do it again to confirm"));
        assert_eq!(group_asks(3, 3).as_deref(), Some("Close 3 pinned or locked tabs? Do it again to confirm"));
    }

    #[test]
    fn the_key_of_the_ask_is_the_groups_own_and_stays_out_of_the_bits_of_the_others() {
        let key = group_confirm_key(&[1, 2, 3]);
        assert_eq!(key, group_confirm_key(&[1, 2, 3]), "the same group is the same key");
        assert_ne!(key, group_confirm_key(&[1, 2, 4]), "another group asks anew");
        for ids in [&[1_u64, 2][..], &[u64::MAX >> 5, 7], &[1 << 40, 1 << 41, 5]] {
            let key = group_confirm_key(ids);
            assert_ne!(key & (1 << 59), 0, "its own bit is set");
            assert_eq!(key & (0b111 << 60), 0, "the bits of a pane's ask, of the bulk closers and of the quit are not touched");
            assert_eq!(key & (1 << 63), 0);
        }
    }
}
