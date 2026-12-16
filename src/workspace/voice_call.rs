//! What a spoken conversation (`voice::turns`, the panel is `call_panel`) takes from the window of one computer: which Thread it can be held with and how that Thread is known again, how the Thread
//! looks now, what its agent said since the last look, the words that go to it, and the way back to it.
//!
//! The Workspace gives the conversation nothing it did not ask for: a Thread that is a Terminal, the Browser, the page of a new tab or an agent that is not among those whose replies are told
//! apart from their work is not offered, and a Thread that is offered is never swapped for another by a switch of the tab in front. Every look is of the pane that the conversation began with.

use super::*;
use crate::chat_ui::voice_agent_of;
use crate::session::{Attempt, Outcome};
use crate::voice::call::{self, Target, Unavailable};
use crate::voice::turns::{Binding, Facts, Look, Refusal};
use gpui_kit::App;

impl Workspace {
    /// The Thread of `pane` as a conversation can be held with it, or why it cannot. The identity in it (`Binding`) is the number of the pane, the computer, the agent, the account that the
    /// agent runs on and which run of the agent it is: the pane keeps its number through a switch of the agent in it and through a restart, and the run is what changes then.
    pub(crate) fn voice_target(&self, pane: PaneId, cx: &App) -> Result<Target, Unavailable> {
        let found = self.panes.get(&pane).ok_or(Unavailable::NotAThread)?;
        if found.page || found.browser.is_some() || !found.shows_chat() {
            return Err(Unavailable::NotAThread);
        }
        let chat = found.chat.as_ref().ok_or(Unavailable::NotAThread)?;
        let terminal = found.terminal.read(cx);
        let log = terminal.chat().ok_or(Unavailable::NotAThread)?;
        if log.agentless || log.who.trim().is_empty() {
            return Err(Unavailable::NoAgent);
        }
        let agent = voice_agent_of(&log.who).ok_or_else(|| Unavailable::OtherAgent(log.who.clone()))?;
        // The accounts are the ones of this computer: what runs on another is told by that computer, and its folders are not looked at from here.
        let account = if self.machine.is_none() {
            limit_go_on::account_of(&log.who, terminal.cwd.as_deref()).map(|dir| call::account_of(Some(&dir))).unwrap_or_default()
        } else {
            String::new()
        };
        let computer = self.machine.clone().unwrap_or_default();
        let binding = Binding {
            thread: u64::from(pane),
            host: computer.clone(),
            agent,
            account,
            generation: call::generation_of(terminal.restarts(), log.session.as_deref()),
        };
        let agent_name = crate::vendors::by_name(&log.who).map_or_else(|| log.who.clone(), |id| id.spec().display_name.to_string());
        // A Thread that nobody named is called by its agent, which says nothing that the head of the panel does not: its folder is what tells it from another.
        let named = self.pane_name(pane, cx);
        let thread = if named == log.who { terminal.folder().unwrap_or(named) } else { named };
        Ok(Target { pane, binding, agent: agent_name, thread, computer, facts: chat.read(cx).voice_facts(cx) })
    }

    /// What the conversation is told of the Thread it began with. A Thread that is gone, is no Thread any more, or is another agent now says no binding, and the conversation pauses.
    pub(crate) fn voice_look(&self, pane: PaneId, cx: &App) -> Look {
        match self.voice_target(pane, cx) {
            Ok(target) => target.look(),
            Err(_) => Look {
                binding: None,
                facts: Facts { takes_text: false, link_up: false, ready: false, over: false, working: false, queued: 0, ask_waits: false, budget_stops: false, first_choice: false },
            },
        }
    }

    /// Whether the pane is still in this window (the Thread was not closed, and was not carried to another window).
    pub(crate) fn voice_pane_is_here(&self, pane: PaneId) -> bool {
        self.panes.contains_key(&pane)
    }

    /// Whether the pane is the one in front, in the tab in front.
    pub(crate) fn voice_pane_in_front(&self, pane: PaneId) -> bool {
        self.tabs.get(self.active).is_some_and(|tab| tab.focused == pane && tab.zoomed.is_none_or(|zoomed| zoomed == pane))
    }

    /// The pane keeps what its agent says from now on, or lets it go (`Terminal::tap_for_voice`).
    pub(crate) fn voice_tap(&self, pane: PaneId, on: bool, cx: &mut Context<Self>) {
        if let Some(found) = self.panes.get(&pane) {
            found.terminal.update(cx, |terminal, _| terminal.tap_for_voice(on));
        }
    }

    /// What the agent of the pane said since the last call, in the order it said it.
    pub(crate) fn voice_events(&self, pane: PaneId, cx: &mut Context<Self>) -> Vec<crate::chat::Event> {
        self.panes.get(&pane).map(|found| found.terminal.update(cx, |terminal, _| terminal.take_tapped())).unwrap_or_default()
    }

    /// The words go to the Thread the way a message of the person's does, and by no other way than that (`ChatView::say_by_voice`): nothing of the field, the files, the queue or the held words is
    /// sent with them or touched by them.
    pub(crate) fn voice_say(&self, pane: PaneId, words: &str, cx: &mut Context<Self>) -> Result<Attempt, Refusal> {
        let Some(chat) = self.panes.get(&pane).filter(|found| found.shows_chat()).and_then(|found| found.chat.clone()) else {
            return Err(Refusal::NoText);
        };
        // The store of accounts is looked at once for this message, here, where the window can: the Thread's own checks do not read the disk.
        let account_moved = self.account_moved(pane, cx);
        chat.update(cx, |chat, cx| chat.say_by_voice(words, account_moved, cx))
    }

    /// Whether the account that the agent of `pane` runs on is no longer the one in use for it, so that its next turn would begin it again in a new session (`acp::engine::account`). The
    /// accounts are the ones of this computer: what runs on another is told by that computer, and its folders are not looked at from here. A program that told nothing of its account says no.
    fn account_moved(&self, pane: PaneId, cx: &App) -> bool {
        if self.machine.is_some() {
            return false;
        }
        let Some(terminal) = self.panes.get(&pane).map(|found| found.terminal.read(cx)) else { return false };
        let Some(log) = terminal.chat() else { return false };
        let now = limit_go_on::account_of(&log.who, terminal.cwd.as_deref()).map(|dir| crate::vendors::session_actions::Said::account_name(&dir));
        log.account_moved_by(now.as_deref())
    }

    /// What the line said of a message that a conversation gave it, once it has.
    pub(crate) fn voice_outcome(&self, pane: PaneId, attempt: Attempt, cx: &App) -> Option<Outcome> {
        self.panes.get(&pane).and_then(|found| found.terminal.read(cx).spoken_outcome(attempt))
    }

    /// The Thread's own Stop, as its button and Escape do it: a request of the person, and never the voice's.
    pub(crate) fn voice_stop_task(&self, pane: PaneId, cx: &mut Context<Self>) {
        if let Some(chat) = self.panes.get(&pane).and_then(|found| found.chat.clone()) {
            chat.update(cx, |chat, cx| chat.stop_for_voice(cx));
        }
    }

    /// The way back to the Thread that a conversation is with: its tab comes to the front and the keyboard goes to it. The conversation is not moved by it, and does not move by the person's going
    /// elsewhere.
    pub(crate) fn voice_show(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(tab) = self.tab_of_pane(pane) else { return false };
        self.select_tab_at(tab, window, cx);
        self.focus_pane(pane, window, cx);
        true
    }

    /// Whether the keyboard is in the pane.
    #[cfg(test)]
    pub(crate) fn voice_pane_has_keyboard(&self, pane: PaneId, window: &Window, cx: &gpui_kit::App) -> bool {
        self.panes.get(&pane).is_some_and(|found| found.focus_handle(cx).is_focused(window))
    }

    /// The panel of a conversation had the keyboard and is gone: it goes back to the pane that is in front, where typing goes on. No tab is changed.
    pub(crate) fn voice_return_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(front) = self.tabs.get(self.active).map(|tab| tab.focused) {
            self.focus_pane(front, window, cx);
        }
    }
}
