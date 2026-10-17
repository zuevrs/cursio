//! A manager: an agent that the person marked as the lead of the panes it started. The mark is the person's word, and the server keeps it
//! (`wire::Request::Manager`, told to every window), so it changes nothing about the pane but what is shown of it: a small badge in the
//! head of the pane, a feed of what its panes do (a section of its row in the Sessions panel and a strip over the field of its chat), and a
//! card in the Board that counts them. Any agent can be one: it is a Claude, a Codex or whatever else, with the `cursio` skill.
//!
//! Telling it what it is to do is a second, separate act, and the person's: "Brief This Manager" puts the words that say where to read how
//! (`cursio --skill`) and which teams there are on its line, and never presses Enter (see `manager::brief_words`).

use super::*;
use crate::design;

/// What the menu of a pane offers about its being a manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ManagerDo {
    Make,
    Unmake,
    Brief,
}

impl Workspace {
    /// Whether the pane has an agent in it that can be marked: one that runs, as the rail counts agents, and that is no manager yet.
    pub(super) fn can_make_manager(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        let key = (self.machine.clone(), id);
        !self.session.is_manager(id) && self.agents(cx).iter().any(|agent| agent.key == key)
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

    /// What the menu of a pane offers about its being a manager: the mark, or the brief and the taking away of the mark.
    pub(super) fn manager_lines(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<(String, String, ManagerDo)> {
        if self.session.is_manager(id) {
            vec![
                ("Brief This Manager".to_string(), "manager-brief".to_string(), ManagerDo::Brief),
                ("Unmark This Manager".to_string(), "manager-unmark".to_string(), ManagerDo::Unmake),
            ]
        } else if self.can_make_manager(id, cx) {
            vec![("Make This Agent a Manager".to_string(), "manager-make".to_string(), ManagerDo::Make)]
        } else {
            Vec::new()
        }
    }

    /// Does what was picked in the menu of a pane about its being a manager, and closes the menu.
    pub(super) fn manager_do(&mut self, what: ManagerDo, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.pane_menu = None;
        self.focus_current(window, cx);
        match what {
            ManagerDo::Make => self.mark_manager(id, true, cx),
            ManagerDo::Unmake => self.mark_manager(id, false, cx),
            ManagerDo::Brief => self.brief_manager(id, window, cx),
        }
        cx.notify();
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
