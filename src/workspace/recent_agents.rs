//! The switcher of recent agents on Control-Tab and Control-Shift-Tab (b3699): a list of the agents that were used last, that the chord opens and the chord moves through while Control is held,
//! and that takes the agent it is on when Control is let go of (or Enter); Escape or a click beside it closes it and takes none. Cursor has the same list in the window of its agents
//! (`openRecentAgents` and `openLeastRecentAgents`): the agent used last first, so that Control-Tab alone flips between the two used last, and Control-Shift-Tab opens it on the one used
//! longest ago. Ten at most, and one that has been quiet for seventy-two hours is not in it.
//!
//! The pure part is first (which agents, in which order, where the highlight starts and where it steps, what letting go of a key means); the window's part comes after it: the state, the
//! keys, the modifiers and the card that is drawn, as the list of agents of `Send` is.

use super::send::recipient_of;
use super::*;
use gpui_kit::{Modifiers, ModifiersChangedEvent};

/// How many agents the list holds.
pub(super) const MOST: usize = 10;
/// How long an agent can have been in the state it is in and still be listed: three days.
pub(super) const WITHIN: Duration = Duration::from_secs(72 * 60 * 60);

/// An agent of a tab of this window, as the list asks of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Candidate {
    pub pane: PaneId,
    /// How long it has been in the state that it is in now.
    pub quiet: Duration,
}

/// The tabs in the order the list takes them: those that were in front, the one last in front first, then those that never were, as the strip has them.
pub(super) fn tab_order(strip: &[u64], visited: &[u64]) -> Vec<u64> {
    let mut order: Vec<u64> = Vec::new();
    for id in visited.iter().chain(strip) {
        if strip.contains(id) && !order.contains(id) {
            order.push(*id);
        }
    }
    order
}

/// The agents of the list, from the candidates in the order of the tabs: one that has been in its state for more than `WITHIN` is left out (the agent the person is in never is: they
/// are there), and the list stops at `MOST`.
pub(super) fn listed(candidates: &[Candidate], here: Option<PaneId>) -> Vec<PaneId> {
    candidates.iter().filter(|agent| agent.quiet <= WITHIN || Some(agent.pane) == here).take(MOST).map(|agent| agent.pane).collect()
}

/// Where the highlight is when the list opens: one step from the agent that the person is in, forward (the agent used before it, which is Control-Tab) or back (the one used longest ago),
/// and where they are in none of them, on the first (the last, going back). Nothing where there is no agent.
pub(super) fn first(rows: &[PaneId], here: Option<PaneId>, forward: bool) -> Option<usize> {
    if rows.is_empty() {
        return None;
    }
    Some(match here.and_then(|pane| rows.iter().position(|row| *row == pane)) {
        Some(at) => step(rows.len(), at, forward),
        None if forward => 0,
        None => rows.len() - 1,
    })
}

/// The highlight one step on, round the end of the list.
pub(super) fn step(len: usize, at: usize, forward: bool) -> usize {
    match (len, forward) {
        (0, _) => 0,
        (_, true) => (at + 1) % len,
        (_, false) => (at + len - 1) % len,
    }
}

/// The modifiers that the chord was pressed with, without Shift (a Shift that goes the other way round is no key that is let go of) and without the function key.
pub(super) fn held_by(modifiers: Modifiers) -> Modifiers {
    Modifiers { shift: false, function: false, ..modifiers }
}

/// Whether what was held when the list opened is let go of: any one of its modifiers is up now. Where the chord had no modifier (a key given to it that has none) nothing is let go of, and
/// Enter takes the row.
pub(super) fn let_go(held: Modifiers, now: Modifiers) -> bool {
    (held.control && !now.control) || (held.alt && !now.alt) || (held.platform && !now.platform)
}

/// One agent of the open list: how it looks, and how long it has been as it is.
pub(super) struct Row {
    pub who: Recipient,
    pub quiet: u64,
}

/// The list while it is open.
pub(super) struct RecentAgents {
    pub rows: Vec<Row>,
    /// The row that the highlight is on.
    pub at: usize,
    /// What the chord was pressed with: letting it go takes the row.
    pub held: Modifiers,
    /// Where the card stands, in points from the corner of the window.
    pub place: (f32, f32),
}

impl Workspace {
    /// The agents of the list as the window has them now, the one used last first: the tabs in the order they were in front (`Goto::visited`), and in a tab the pane that has the keyboard
    /// first. An agent on another computer, one that was not started in a pane, and an entry that stands for a computer that cannot be reached are no agents of this window's tabs.
    fn recent_agents_now(&self, cx: &gpui_kit::App) -> Vec<Row> {
        let agents = self.agents(cx);
        let strip: Vec<u64> = self.tabs.iter().map(|tab| tab.id).collect();
        let here = self.tabs.get(self.active).map(|tab| tab.focused);
        let mut candidates: Vec<(Candidate, Recipient, u64)> = Vec::new();
        for id in tab_order(&strip, self.goto.visited()) {
            let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) else { continue };
            let mut panes = self.float.panes(tab);
            // The pane that has the keyboard in its tab is the one that was used last there.
            if let Some(at) = panes.iter().position(|pane| *pane == tab.focused) {
                panes.swap(0, at);
            }
            for pane in panes {
                let Some(agent) = agents.iter().find(|agent| agent.key.1 == pane && agent.key.0 == self.machine && agent.outside.is_none() && agent.gone.is_none()) else { continue };
                candidates.push((Candidate { pane, quiet: Duration::from_secs(agent.for_secs) }, recipient_of(agent), agent.for_secs));
            }
        }
        let panes: Vec<Candidate> = candidates.iter().map(|(candidate, ..)| *candidate).collect();
        listed(&panes, here)
            .into_iter()
            .filter_map(|pane| candidates.iter().find(|(candidate, ..)| candidate.pane == pane))
            .map(|(_, who, quiet)| Row { who: who.clone(), quiet: *quiet })
            .collect()
    }

    /// Control-Tab (forward) or Control-Shift-Tab (back): opens the list on the agent one step from where the person is, and steps the highlight when it is open already.
    fn recent_agents_chord(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.recent.as_mut() {
            open.at = step(open.rows.len(), open.at, forward);
            cx.notify();
            return;
        }
        let rows = self.recent_agents_now(cx);
        let here = self.tabs.get(self.active).map(|tab| tab.focused);
        let panes: Vec<PaneId> = rows.iter().map(|row| row.who.pane).collect();
        let size = crate::scale::viewport(window);
        self.recent = Some(RecentAgents {
            at: first(&panes, here, forward).unwrap_or(0),
            rows,
            held: held_by(window.modifiers()),
            place: (f32::from(size.width) / 2.0 - 160.0, f32::from(size.height) * 0.22),
        });
        self.pane_menu = None;
        self.files_menu = None;
        self.mark_menu = None;
        window.focus(&self.recent_focus, cx);
        cx.notify();
    }

    pub(super) fn on_open_recent_agents(&mut self, _: &OpenRecentAgents, window: &mut Window, cx: &mut Context<Self>) {
        self.recent_agents_chord(true, window, cx);
    }

    pub(super) fn on_open_least_recent_agents(&mut self, _: &OpenLeastRecentAgents, window: &mut Window, cx: &mut Context<Self>) {
        self.recent_agents_chord(false, window, cx);
    }

    /// The list is put away and no agent is taken.
    pub(super) fn close_recent_agents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.recent.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// The list is put away, and the window goes to the agent of its row `ix`: its tab comes to the front and the keyboard is in its pane.
    pub(super) fn take_recent_agent(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.recent.take() else { return };
        self.focus_current(window, cx);
        if let Some(pane) = open.rows.get(ix).map(|row| row.who.pane).filter(|pane| self.panes.contains_key(pane)) {
            let _ = self.go_to_pane(pane, window, cx);
            // Its tab is in front; in a tab of several panes the keyboard goes to the one that was picked.
            self.focus_pane(pane, window, cx);
        }
        cx.notify();
    }

    /// The modifiers changed (the root hears it wherever the keyboard is): what the chord was pressed with is let go of, and the row that the highlight is on is taken.
    pub(super) fn on_recent_agents_modifiers(&mut self, event: &ModifiersChangedEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.recent.as_ref() else { return };
        if let_go(open.held, event.modifiers) {
            let at = open.at;
            self.take_recent_agent(at, window, cx);
        }
    }

    /// The keys of the open list that the chord is not: the arrows and Tab move, Home and End go to the first and the last agent, Enter takes the row. Escape is the overlay's own. The page keys are not
    /// the list's: with Control held they are the next and the previous tab on a PC.
    pub(super) fn recent_agents_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.recent.as_mut() else { return };
        let len = open.rows.len();
        match event.keystroke.key.as_str() {
            "down" | "j" => open.at = step(len, open.at, true),
            "up" | "k" => open.at = step(len, open.at, false),
            key @ ("home" | "end") => open.at = controls::step(open.at, key, len, controls::PAGE),
            "tab" => open.at = step(len, open.at, !event.keystroke.modifiers.shift),
            "enter" => {
                let at = open.at;
                cx.stop_propagation();
                self.take_recent_agent(at, window, cx);
                return;
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The card of the list: a row for each agent (its mark, its name, the tab or folder it works in, how long ago it was last at something), the highlighted one lit.
    pub(super) fn render_recent_agents(&self, open: &RecentAgents, window_size: (f32, f32), cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let height = widgets::menu_height(open.rows.len().max(1), 0);
        let mut rows: Vec<gpui_kit::AnyElement> = Vec::new();
        if open.rows.is_empty() {
            rows.push(div().px(px(10.0)).py(px(6.0)).text_size(px(12.5)).text_color(theme.text_faint).child(tr!("No recent agents")).into_any_element());
        }
        for (ix, row) in open.rows.iter().enumerate() {
            let who = &row.who;
            let ring = match who.look {
                rail::Look::Working => Some(theme.working()),
                rail::Look::Waiting => Some(theme.waiting),
                rail::Look::Error => Some(theme.danger),
                _ => None,
            };
            let age = (row.quiet >= 60).then(|| crate::elapsed::span(row.quiet));
            let hint = match (&who.place, age) {
                (Some(place), Some(age)) => Some(format!("{place}  \u{b7}  {age}")),
                (Some(place), None) => Some(place.clone()),
                (None, Some(age)) => Some(age),
                (None, None) => None,
            };
            rows.push(
                probe::named(
                    widgets::menu_row(
                        ("recent-agent", ix),
                        who.name.clone(),
                        hint.map(Into::into),
                        Some(widgets::disc(20.0, who.tint, who.face.clone(), ring, theme).into_any_element()),
                        true,
                        open.at == ix,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.take_recent_agent(ix, window, cx);
                    })),
                    move || format!("recent-agent-{ix}"),
                )
                .into_any_element(),
            );
        }
        let this = cx.entity();
        let dismiss: widgets::MenuDismiss = Rc::new({
            let this = this.clone();
            move |window, cx| this.update(cx, |this, cx| this.close_recent_agents(window, cx))
        });
        let keys: widgets::MenuKeys = Rc::new(move |event, window, cx| this.update(cx, |this, cx| this.recent_agents_key(event, window, cx)));
        popover_kit::overlay_lit("recent-agents", &self.recent_focus, open.place, window_size, 320.0, height, rows, None, Some(keys), Some(open.at), dismiss, theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(pane: PaneId, hours: u64) -> Candidate {
        Candidate { pane, quiet: Duration::from_secs(hours * 3600) }
    }

    #[test]
    fn the_tabs_go_by_when_they_were_in_front_and_those_never_in_front_follow_in_the_order_of_the_strip() {
        let strip = [1, 2, 3, 4, 5];
        assert_eq!(tab_order(&strip, &[3, 1]), [3, 1, 2, 4, 5]);
        // A tab that is gone from the strip is not listed, and a tab that is listed twice is taken once.
        assert_eq!(tab_order(&strip, &[9, 2, 2, 5]), [2, 5, 1, 3, 4]);
        assert_eq!(tab_order(&strip, &[]), [1, 2, 3, 4, 5]);
        assert!(tab_order(&[], &[1, 2]).is_empty());
    }

    #[test]
    fn an_agent_quiet_for_more_than_seventy_two_hours_is_not_listed_and_the_list_stops_at_ten() {
        let all = [agent(1, 1), agent(2, 72), agent(3, 73), agent(4, 100), agent(5, 0)];
        assert_eq!(listed(&all, None), [1, 2, 5], "72 hours is in and 73 is out");
        // The agent that the person is in is there, however long it has been quiet.
        assert_eq!(listed(&all, Some(4)), [1, 2, 4, 5]);
        let many: Vec<Candidate> = (0..15).map(|pane| agent(pane, 0)).collect();
        let kept = listed(&many, None);
        assert_eq!(kept.len(), MOST);
        assert_eq!(kept, (0..10).collect::<Vec<_>>(), "the ones used last are the ones kept");
    }

    #[test]
    fn the_highlight_starts_one_step_from_where_the_person_is_and_goes_round_the_end() {
        let rows = [10, 11, 12, 13];
        // In the agent used last, Control-Tab is the one before it, and Control-Shift-Tab the one used longest ago.
        assert_eq!(first(&rows, Some(10), true), Some(1));
        assert_eq!(first(&rows, Some(10), false), Some(3));
        assert_eq!(first(&rows, Some(12), true), Some(3));
        assert_eq!(first(&rows, Some(13), true), Some(0));
        // In none of them: the first, or the last going back.
        assert_eq!(first(&rows, Some(99), true), Some(0));
        assert_eq!(first(&rows, None, false), Some(3));
        assert_eq!(first(&[], Some(1), true), None);
        let order: Vec<usize> = std::iter::successors(Some(0), |at| Some(step(4, *at, true))).take(6).collect();
        assert_eq!(order, [0, 1, 2, 3, 0, 1]);
        assert_eq!(step(4, 0, false), 3);
        assert_eq!(step(1, 0, true), 0);
        assert_eq!(step(0, 0, true), 0);
    }

    #[test]
    fn letting_go_of_what_the_chord_was_pressed_with_takes_the_row_and_shift_alone_does_not() {
        let control = Modifiers { control: true, ..Modifiers::none() };
        let with_shift = Modifiers { control: true, shift: true, ..Modifiers::none() };
        assert_eq!(held_by(with_shift), control, "Shift is not what is held");
        assert!(!let_go(control, control), "still held");
        assert!(!let_go(control, with_shift), "a Shift that comes and goes changes nothing");
        assert!(let_go(control, Modifiers::none()), "Control let go of");
        assert!(let_go(control, Modifiers { shift: true, ..Modifiers::none() }));
        // A chord that had none has nothing to let go of.
        assert!(!let_go(Modifiers::none(), Modifiers::none()));
        let command = Modifiers { platform: true, ..Modifiers::none() };
        assert!(let_go(command, control) && !let_go(command, command));
    }
}
