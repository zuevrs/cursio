//! A manager: an agent that the person marked as the lead of the panes it started. The mark is the person's word, and the server keeps it
//! (`wire::Request::Manager`, told to every window), so it changes nothing about the pane but what is shown of it: a small badge in the
//! head of the pane, a feed of what its panes do (a section of its row in the Sessions panel and a strip over the field of its chat), and a
//! card in the Board that counts them. Any agent can be one: it is a Claude, a Codex or whatever else, with the `cursio` skill.
//!
//! Telling it what it is to do is a second, separate act, and the person's: "Brief This Manager" puts the words that say where to read how
//! (`cursio --skill`) and which teams there are on its line, and never presses Enter (see `manager::brief_words`).
//!
//! A pane that was not started by the manager can be put under it after the fact (`wire::Request::Adopt`): by carrying a row of the Sessions
//! panel, a tab or the head of a pane onto the row of the manager, or by "Add to Manager" in the menu of the pane, which lists the managers.
//! From then on the pane is the manager's as if it had started it: its turns are reported to it and counted in its feed. The window checks
//! what it can see itself (a circle); the caps are the server's to say, from the settings of the computer it is on.

use super::*;
use crate::{asked, design, family};
use gpui_kit::Div;
use std::time::Duration;

/// How long after it asked the window says what the server did with a pane it was asked to put under a manager.
const ADOPT_WAIT: Duration = Duration::from_secs(10);

/// What the menu of a pane offers about its being a manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ManagerDo {
    Make,
    Unmake,
    Brief,
    /// A list of the managers opens, and the pane goes under the one that is picked.
    Adopt,
}

/// The row of an agent in the Sessions panel, carried: dropped on the row of a manager, the agent goes under it.
#[derive(Clone)]
pub(super) struct DraggedAgent {
    pub id: PaneId,
    pub label: SharedString,
}

impl Workspace {
    /// Whether the pane has an agent in it that runs, as the rail counts agents.
    fn has_agent(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        let key = (self.machine.clone(), id);
        self.agents(cx).iter().any(|agent| agent.key == key)
    }

    /// Whether the pane has an agent in it that can be marked: one that runs, and that is no manager yet.
    pub(super) fn can_make_manager(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        !self.session.is_manager(id) && self.has_agent(id, cx)
    }

    /// The managers that the agent in a pane could be put under, in the order that agents are offered: the other agents that are marked,
    /// but not the one that it is under already.
    fn managers_for(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<Recipient> {
        let under = self.session.parent_pane(id);
        let managers = self.agent_choices(cx);
        managers.into_iter().filter(|who| who.pane != id && Some(who.pane) != under && self.session.is_manager(who.pane)).collect()
    }

    /// Marks the agent in a pane as a manager, or takes the mark away. It changes nothing about the pane but what is shown of it, and
    /// it is kept with the layout.
    pub(super) fn mark_manager(&mut self, id: PaneId, on: bool, cx: &mut Context<Self>) {
        if !self.panes.contains_key(&id) || self.session.is_manager(id) == on {
            return;
        }
        self.session.set_manager(id, on);
        self.touch(cx);
        let said = if on { "Marked as a manager" } else { "Manager mark taken away" };
        self.say(id, said.to_string(), false, cx);
        cx.notify();
    }

    /// Puts the words that tell a manager how to lead on its line, for the person to read and send: where to read how (`cursio --skill`)
    /// and the names of the teams. Nothing is sent. A conversation takes them in its field; a program in a terminal is typed them by the
    /// server, which does so through its typing guard: not over a question that waits for the person, and not while the agent is at work
    /// (it waits for it to be idle).
    pub(super) fn brief_manager(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if !self.session.is_manager(id) {
            return;
        }
        let Some(pane) = self.panes.get(&id) else {
            return;
        };
        let words = crate::manager::brief_words();
        let chat = pane.chat.clone().filter(|_| pane.shows_chat());
        self.reveal(id, window, cx);
        match chat {
            Some(chat) => chat.update(cx, |chat, cx| chat.add_text(&format!("{words} "), window, cx)),
            None => self.session.request(&Request::Say { pane: id, text: words, enter: false, from: None, when_idle: true, force: false }),
        }
        self.say(id, "The brief is on its line: read it, then send".to_string(), false, cx);
    }

    /// What the menu of a pane offers about its being a manager: the mark, or the brief and the taking away of the mark; and, for an agent
    /// when there is a manager it is not under, the way to put it under one.
    pub(super) fn manager_lines(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<(String, String, ManagerDo)> {
        let mut lines = if self.session.is_manager(id) {
            vec![
                ("Brief This Manager".to_string(), "manager-brief".to_string(), ManagerDo::Brief),
                ("Unmark This Manager".to_string(), "manager-unmark".to_string(), ManagerDo::Unmake),
            ]
        } else if self.can_make_manager(id, cx) {
            vec![("Make This Agent a Manager".to_string(), "manager-make".to_string(), ManagerDo::Make)]
        } else {
            Vec::new()
        };
        if self.has_agent(id, cx) && !self.managers_for(id, cx).is_empty() {
            lines.push(("Add to Manager\u{2026}".to_string(), "manager-adopt".to_string(), ManagerDo::Adopt));
        }
        lines
    }

    /// Does what was picked in the menu of a pane about its being a manager, and closes the menu.
    pub(super) fn manager_do(&mut self, what: ManagerDo, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.pane_menu = None;
        self.focus_current(window, cx);
        match what {
            ManagerDo::Make => self.mark_manager(id, true, cx),
            ManagerDo::Unmake => self.mark_manager(id, false, cx),
            ManagerDo::Brief => self.brief_manager(id, window, cx),
            ManagerDo::Adopt => self.pick_manager_for(id, window, cx),
        }
        cx.notify();
    }

    /// Opens the list of the managers that the agent in `id` could go under: the pane goes under the one that is picked (`Send::Adopt`).
    fn pick_manager_for(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let managers = self.managers_for(id, cx);
        if managers.is_empty() {
            self.say_here("There is no manager to add it to".to_string(), true, cx);
            return;
        }
        self.open_pick(Send::Adopt(id), managers, window, cx);
    }

    /// Puts the agent in `pane` under the manager in `manager`, as if the manager had started it: the person carried it onto the manager,
    /// or picked the manager from the list. What the window can see is wrong is said at once (a circle: the manager is under the pane
    /// already); the caps of the settings are the server's to say, and it is asked. Nothing changes here until the server tells that it did
    /// (`adoption_heard`), or refused (`adoption_refused`).
    pub(super) fn adopt_under(&mut self, pane: PaneId, manager: PaneId, cx: &mut Context<Self>) {
        if pane == manager || !self.session.is_manager(manager) || !self.panes.contains_key(&pane) {
            return;
        }
        let (child, lead) = (self.pane_name(pane, cx), self.pane_name(manager, cx));
        if self.session.parent_pane(pane) == Some(manager) {
            self.say_here(format!("{child} is under {lead} already"), false, cx);
            return;
        }
        if family::is_under(manager, pane, |id| self.session.parent_pane(id)) {
            self.say_here(format!("Not added: {lead} is under {child}"), true, cx);
            return;
        }
        self.adopting = Some((pane, manager, std::time::Instant::now()));
        self.session.adopt(pane, manager);
    }

    /// A tab was carried onto a manager: the pane that has the keyboard in it goes under it.
    pub(super) fn adopt_tab_under(&mut self, tab: u64, manager: PaneId, cx: &mut Context<Self>) {
        if let Some(pane) = self.tabs.iter().find(|found| found.id == tab).map(|found| found.focused) {
            self.adopt_under(pane, manager, cx);
        }
    }

    /// The server says that `pane` has a parent. When this window asked for it a moment ago, it says so where the person is looking; what
    /// other windows or the agents do is drawn, and not said.
    pub(super) fn adoption_heard(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let Some((asked, manager, at)) = self.adopting else { return };
        if asked != pane || self.session.parent_pane(pane) != Some(manager) {
            return;
        }
        self.adopting = None;
        if at.elapsed() < ADOPT_WAIT {
            let said = format!("{} is under {} now", self.pane_name(pane, cx), self.pane_name(manager, cx));
            self.say_here(said, false, cx);
        }
    }

    /// The server refused to start counting a pane that this window asked to put under `manager` as that manager's: the caps are said
    /// where the person is looking, as the row of the manager says them (`family::refusal_note`).
    pub(super) fn adoption_refused(&mut self, manager: PaneId, cx: &mut Context<Self>) {
        let Some((_, asked, at)) = self.adopting else { return };
        if asked != manager {
            return;
        }
        self.adopting = None;
        if let Some(message) = asked::refusal_of(manager).filter(|_| at.elapsed() < ADOPT_WAIT) {
            let note = family::refusal_note(&message);
            self.say_here(format!("Not added: {}", note.strip_prefix("refused: ").unwrap_or(&note)), true, cx);
        }
    }

    /// Makes the row of an agent in the Sessions panel carry the agent (`DraggedAgent`) and, when the agent is a manager, take what is
    /// carried onto it: another agent's row, a tab (its pane that has the keyboard), or the head of a pane.
    pub(super) fn family_drag(&self, row: Stateful<Div>, pane: PaneId, label: SharedString, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let lit = move |style: gpui_kit::StyleRefinement| style.bg(design::selected(&theme, design::Tone::Ground));
        let row = row.on_drag(DraggedAgent { id: pane, label }, move |carried, _, _, cx| {
            cx.new(|_| TabGhost::new(carried.label.clone(), theme))
        });
        if !self.session.is_manager(pane) {
            return row;
        }
        row.drag_over::<DraggedAgent>(move |style, carried, _, _| if carried.id == pane { style } else { lit(style) })
            .on_drop(cx.listener(move |this, carried: &DraggedAgent, _, cx| {
                cx.stop_propagation();
                this.adopt_under(carried.id, pane, cx);
            }))
            .drag_over::<DraggedTab>(move |style, _, _, _| lit(style))
            .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                cx.stop_propagation();
                this.adopt_tab_under(carried.id, pane, cx);
            }))
            .drag_over::<DraggedPane>(move |style, carried, _, _| if carried.id == pane { style } else { lit(style) })
            .on_drop(cx.listener(move |this, carried: &DraggedPane, _, cx| {
                cx.stop_propagation();
                this.adopt_under(carried.id, pane, cx);
            }))
    }

    /// The small badge of a manager: a crown and its word, or the crown alone where there is no room for the word. It is in the head of
    /// the pane after the name, and what a script clicks to find out whether the pane is one is `pane-manager-N`.
    pub(super) fn manager_badge(&self, id: PaneId, icon_only: bool) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let quiet = design::quiet(&theme);
        probe::named(
            div()
                .id(("pane-manager", id))
                .flex_none()
                .h(px(18.0))
                .px(px(if icon_only { 5.0 } else { 7.0 }))
                .flex()
                .items_center()
                .gap(px(4.0))
                .rounded_full()
                .bg(quiet.fill)
                .text_size(px(11.0))
                .text_color(theme.text_dim)
                .tooltip(widgets::tip("Manager", Some("The agents it starts report to it"), None, theme))
                .child(glyph(assets::CROWN, controls::ICON_SMALL, theme.text_dim))
                .when(!icon_only, |badge| badge.child("Manager")),
            move || format!("pane-manager-{id}"),
        )
        .into_any_element()
    }
}
